# Auditoria do Handoff e da continuidade de tarefas

**Data:** 09/12/2026  
**Branch:** `main`  
**HEAD auditado:** `2286ce2e2ea90898a836968ecde31f73a0c44181`  
**Escopo original:** leitura estática do código, documentação e contratos SQLite. **Atualização:** integração inicial do contrato canônico no commit `c52bf7670290fe8bd74af884fbbd77b926a8bd31`.

## Conclusão executiva

O Grifo já possui uma primeira implementação funcional de Task Intelligence e continuidade: tarefas persistidas, histórico de estados, montagem de contexto, snapshots JSON versionados e associação de missões/artefatos observados pelo Sentinela.

A integração atual já possui um contrato canônico independente de executor, com versão de schema própria, e separa o JSON persistido da projeção textual neutra. Ainda não há adaptadores específicos para cada executor nem retomada/restauração de versões individuais.

## O que existe no código

### 1. Persistência de tarefas e snapshots

Responsabilidades atuais: `src/ant_hat.rs` administra tarefas, estados e montagem de contexto; `src/handoff.rs` transforma esse contexto e administra snapshots.

Banco: `Database/work_tasks.sqlite3` (resolvido pelo catálogo/camada de caminhos).

Tabelas verificadas no DDL:
- `work_tasks`: objetivo, modo, escopo, não-objetivos, critérios, verificações, estado e timestamps.
- `work_task_status_history`: transições, observação, origem e timestamp.
- `work_task_handoffs`: `task_id`, número da versão, `snapshot_json`, timestamp e unicidade por tarefa/versão.

As versões são incrementadas por `MAX(version)+1` e inseridas em transação imediata pelo Handoff. Snapshots novos usam `format: grifo.handoff` e `schema_version` próprio; snapshots antigos continuam armazenados e são retornados sem reinterpretação.

### 2. Montagem do contexto

`context_packet_with_workspace` reúne:
- TaskSpec atual;
- histórico de estados;
- continuidade do Sentinela (artefatos, missões e eventos);
- estado Git e commits recentes, quando disponíveis;
- até três mapas existentes da Árvore selecionados por correspondência lexical;
- índices lógicos e símbolos já indexados;
- memória histórica externa, marcada explicitamente como não verificada;
- pacote textual `packet`, produzido por `render_packet` e enriquecido com contexto. Esse pacote é usado na resposta de contexto, mas não é copiado para os snapshots canônicos novos.

A recuperação do projeto é somente leitura. Não varre arquivos, não reconstrói índices e não sincroniza Git automaticamente.

### 3. Sentinela

Arquivo: `src/sentinel.rs`.

O Sentinela associa missões a tarefas por `work_task_id`, registra eventos e artefatos observados pelo runner, guarda hashes antes/depois quando disponíveis e revalida os hashes conhecidos na retomada. A cobertura é limitada às operações mediadas pelas ferramentas observadas; não é monitoramento universal.

O banco `sentinel.sqlite3` mantém o diário de execução. A ligação com `work_tasks.sqlite3` é lógica por identificador, não uma FK entre bancos.

### 4. API confirmada

Em `src/server.rs`:
- `POST/GET /api/work-tasks`
- `GET /api/work-tasks/{id}`
- `GET /api/work-tasks/{id}/packet`
- `GET /api/work-tasks/{id}/context`
- `POST/GET /api/work-tasks/{id}/handoffs`
- `PUT /api/work-tasks/{id}/status`
- `GET /api/work-tasks/{id}/status-history`

A API de handoffs cria versões e lista versões. O Handoff já persiste snapshots canônicos novos e preserva leitura de snapshots legados. Ainda não há endpoint dedicado para recuperar uma versão individual por ID/versão nem para restaurar uma versão antiga como estado corrente.

## O que ainda falta para completar o Handoff independente de modelo

1. **Decisões e progresso:** conectar fontes estruturadas confiáveis para preencher decisões, progresso concluído, pendências e bloqueios. A integração não inventa esses dados quando as fontes não os fornecem.
2. **Adaptadores por executor:** criar adaptadores específicos que projetem o mesmo contrato para formatos aceitos por diferentes executores, sem alterar o JSON canônico.
3. **Retomada de versão específica:** adicionar leitura por ID/versão e definir política explícita de retomada, comparação e restauração, sem sobrescrever silenciosamente o estado atual.
4. **Integridade do contexto:** registrar frescor/hash das referências relevantes e tratar divergências como bloqueios ou perguntas, não como atualização automática.
5. **Proveniência:** ampliar a associação entre evidências, artefatos e fontes do Sentinela/OctopusHAT sem promover histórico ou inferência a fato confirmado.
6. **Testes comportamentais:** ampliar os testes para persistência SQLite, compatibilidade de snapshots legados, troca de executor, JSON inválido/desconhecido e retomada.
7. **Conexão com OctopusHAT:** receber pacotes de conhecimento com proveniência, mantendo a distinção entre documentado, observado, confirmado, histórico e inferido.

## Divergências documentais encontradas

- `docs/AI-HANDOFF.md` ainda dizia que Task Intelligence estava em implementação sem Task Packet/Context Builder/handoff versionado, contradizendo o código e o status.
- O mesmo documento dizia que o Context Builder não consultava Git/Árvore/índice, embora `retrieve_project_context` já consulte Git, mapas, índices lógicos e símbolos existentes.
- O README continha uma frase antiga dizendo que a montagem automática do contexto e a persistência completa eram etapas futuras.
- O README apontava AI-CODE-MAP, AI-DATA-MODEL e AI-API-REFERENCE em `docs/`, mas esses arquivos estão em `docs/regras_gerais/entrada/`.
- A especificação Task Intelligence está em `docs/regras_gerais/entrada/TASK-INTELLIGENCE.md`, não em `docs/TASK-INTELLIGENCE.md`.

As correções de status e links foram aplicadas ao README e ao guia de continuidade nesta mesma etapa. Os documentos de entrada continuam sendo material de referência/triagem; não foram promovidos para `verdades/` sem revisão de seu escopo completo.

## Próxima sequência recomendada

1. Implementar adaptadores específicos por executor sobre o contrato canônico.
2. Conectar decisões e progresso a fontes estruturadas sem duplicar dados.
3. Implementar consulta/retomada de versões específicas e verificações de integridade do contexto.
4. Integrar o Handoff ao OctopusHAT com proveniência preservada.

**Decisão de segurança:** não criar um novo banco nem duplicar o diário do Sentinela. Reutilizar `work_task_handoffs` como armazenamento de versões, após definir migração e compatibilidade do novo formato.

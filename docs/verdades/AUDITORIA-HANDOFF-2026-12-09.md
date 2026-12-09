# Auditoria do Handoff e da continuidade de tarefas

**Data:** 09/12/2026  
**Branch:** `main`  
**HEAD auditado:** `2286ce2e2ea90898a836968ecde31f73a0c44181`  
**Escopo:** leitura estática do código, documentação e contratos SQLite. Nenhum código de execução foi alterado nesta auditoria.

## Conclusão executiva

O Grifo já possui uma primeira implementação funcional de Task Intelligence e continuidade: tarefas persistidas, histórico de estados, montagem de contexto, snapshots JSON versionados e associação de missões/artefatos observados pelo Sentinela.

Isso **não equivale ainda ao Handoff independente de modelo definido como objetivo arquitetural**. Hoje, o snapshot guarda simultaneamente dados estruturados e um campo textual `packet` renderizado para o executor. Ainda não há um contrato canônico de missão com versão de schema própria e adaptadores explícitos por executor.

## O que existe no código

### 1. Persistência de tarefas e snapshots

Arquivo proprietário: `src/task_intelligence.rs`.

Banco: `Database/work_tasks.sqlite3` (resolvido pelo catálogo/camada de caminhos).

Tabelas verificadas no DDL:
- `work_tasks`: objetivo, modo, escopo, não-objetivos, critérios, verificações, estado e timestamps.
- `work_task_status_history`: transições, observação, origem e timestamp.
- `work_task_handoffs`: `task_id`, número da versão, `snapshot_json`, timestamp e unicidade por tarefa/versão.

As versões são incrementadas por `MAX(version)+1` e inseridas em transação. O snapshot salvo é o JSON retornado por `context_packet_with_workspace`.

### 2. Montagem do contexto

`context_packet_with_workspace` reúne:
- TaskSpec atual;
- histórico de estados;
- continuidade do Sentinela (artefatos, missões e eventos);
- estado Git e commits recentes, quando disponíveis;
- até três mapas existentes da Árvore selecionados por correspondência lexical;
- índices lógicos e símbolos já indexados;
- memória histórica externa, marcada explicitamente como não verificada;
- pacote textual `packet`, produzido por `render_packet` e enriquecido com contexto.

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

A API de handoffs cria versões e lista versões. Não foi identificado endpoint dedicado para recuperar uma versão individual por ID/versão nem para restaurar uma versão antiga como estado corrente.

## O que ainda falta para o Handoff independente de modelo

1. **Contrato canônico:** definir um objeto de missão estruturado que represente intenção, escopo, restrições, critérios, decisões, progresso, pendências, evidências e referências.
2. **Versionamento de schema:** incluir versão do formato dentro do próprio JSON, independente do contador de versões da tarefa na tabela.
3. **Separar conteúdo de apresentação:** o snapshot canônico não deve depender de `packet` em Markdown/texto. O pacote textual deve ser uma projeção gerada por adaptador.
4. **Adaptadores por executor:** converter o mesmo contrato para os formatos aceitos por modelos/provedores diferentes sem alterar a missão original.
5. **Proveniência e confiança:** diferenciar fato observado, declaração do executor, inferência, decisão humana e informação histórica não verificada.
6. **Retomada de versão específica:** definir consulta, comparação e política de retomada de snapshots antigos, sem sobrescrever silenciosamente o estado atual.
7. **Integridade do contexto:** registrar frescor/hash das referências relevantes e tratar divergências como bloqueios ou perguntas, não como atualização automática.
8. **Testes comportamentais:** testar troca entre executores, snapshots antigos, JSON inválido/desconhecido, divergência de hashes, retomada e preservação de missão após encerramento de sessão.

## Divergências documentais encontradas

- `docs/AI-HANDOFF.md` ainda dizia que Task Intelligence estava em implementação sem Task Packet/Context Builder/handoff versionado, contradizendo o código e o status.
- O mesmo documento dizia que o Context Builder não consultava Git/Árvore/índice, embora `retrieve_project_context` já consulte Git, mapas, índices lógicos e símbolos existentes.
- O README continha uma frase antiga dizendo que a montagem automática do contexto e a persistência completa eram etapas futuras.
- O README apontava AI-CODE-MAP, AI-DATA-MODEL e AI-API-REFERENCE em `docs/`, mas esses arquivos estão em `docs/regras_gerais/entrada/`.
- A especificação Task Intelligence está em `docs/regras_gerais/entrada/TASK-INTELLIGENCE.md`, não em `docs/TASK-INTELLIGENCE.md`.

As correções de status e links foram aplicadas ao README e ao guia de continuidade nesta mesma etapa. Os documentos de entrada continuam sendo material de referência/triagem; não foram promovidos para `verdades/` sem revisão de seu escopo completo.

## Próxima sequência recomendada

1. Validar e consolidar este diagnóstico documental.
2. Especificar o contrato canônico do Handoff (sem criar tabelas novas ainda).
3. Definir adaptadores de saída e política de retomada/versionamento.
4. Só então avaliar migração compatível do schema atual e implementação.

**Decisão de segurança:** não criar um novo banco nem duplicar o diário do Sentinela. Reutilizar `work_task_handoffs` como armazenamento de versões, após definir migração e compatibilidade do novo formato.

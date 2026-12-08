# Arquitetura modular e execução concorrente — visão de longo prazo

**Classificação:** futuro longo / arquitetura-alvo  
**Estado:** proposta arquitetural. Os diretórios e componentes descritos aqui não devem ser presumidos como já implementados.

## Decisão central

**Dividir para conquistar.** O Grifo poderá ter um núcleo de orquestração pequeno e módulos especializados. O núcleo recebe objetivos, cria e coordena tarefas, aplica políticas e consolida evidências. Ele não precisa executar pessoalmente indexação, inspeção Git, análise de símbolos, busca de contexto, validação ou chamadas a provedores.

Separar responsabilidades não significa multiplicar agentes de IA. A maioria dos trabalhadores pode ser código Rust determinístico, executado sem consumir tokens. Modelos devem ser convocados quando houver interpretação, planejamento ou julgamento semântico que realmente exija IA.

## Regras arquiteturais desejadas

1. O núcleo coordena; módulos executam tarefas delimitadas.
2. Módulos comunicam-se por contratos tipados e resultados estruturados.
3. Toda tarefa declara custo aproximado, classe de recurso, prioridade, dependências, cancelabilidade, idempotência e evidências esperadas.
4. Concorrência é limitada e adaptativa.
5. Operações de CPU, I/O e rede têm limites separados.
6. Escritas concorrentes no mesmo SQLite são serializadas.
7. O estado de tarefas importantes é persistido para retomada após falha ou reinício.
8. Falhas são isoladas por tarefa; dependências bloqueadas não são declaradas concluídas.
9. Módulos não declaram sucesso sem evidências verificáveis.
10. O perfil padrão prioriza memória baixa e responsividade.

## Organização de diretórios desejada

A migração deverá ser incremental, sem uma grande reescrita e sem quebrar as rotas atuais de uma só vez.

```text
src/
  core/
    orchestrator.rs
    scheduler.rs
    task.rs
    resource_budget.rs
    registry.rs
  domain/
    contracts/
    errors.rs
    evidence.rs
  modules/
    providers/
    workspace/
    git/
    code_index/
    relations/
    context/
    validation/
    watcher/
    learning/
  storage/
    sqlite/
      connection.rs
      migrations.rs
      repositories/
      writer.rs
  api/
    http/
    mcp/
  telemetry/
```

Os módulos existentes continuam válidos durante a transição. Cada migração deve mover uma responsabilidade por vez e manter fachadas temporárias para compatibilidade.

## Persistência

A pasta de storage deverá ser dona das conexões, migrações, transações e repositórios SQLite. Handlers de API não devem escrever SQL diretamente.

Não criar automaticamente um arquivo SQLite para cada módulo. A separação física será decidida por ciclo de vida, volume, isolamento e contenção. Cada banco terá migrações versionadas, identificadores estáveis e política de backup/restauração. Referências entre bancos usarão IDs estáveis e não dependerão de rowids locais.

## Concorrência SQLite

- Não compartilhar uma mesma rusqlite::Connection entre tarefas async.
- Executar operações bloqueantes via executor apropriado.
- Serializar escrita por banco quando houver disputa.
- Agrupar pequenas gravações em transações.
- Nunca manter transação aberta enquanto espera rede ou modelo.
- Medir contenção antes de separar bancos.

## Orquestração

O scheduler poderá receber tarefas tipadas e construir um DAG quando houver dependências. Tarefas independentes poderão executar em paralelo, respeitando limites de recursos, cancelamento e evidências.

## Critério para promoção ao futuro próximo

Uma parte desta visão só deve ser promovida para `docs/futuroproximo/` quando houver objetivo priorizado, escopo implementável, dependências identificadas e critérios de aceitação. Quando implementada e validada, seu estado real deve ser documentado em `docs/verdades/`.

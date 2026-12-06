# Arquitetura modular e execução concorrente — Grifo Agent

## Decisão central

**Dividir para conquistar.** O Grifo terá um núcleo de orquestração pequeno e módulos especializados. O núcleo recebe objetivos, cria e coordena tarefas, aplica políticas e consolida evidências. Ele não executa pessoalmente indexação, inspeção Git, análise de símbolos, busca de contexto, validação ou chamadas a provedores.

Separar responsabilidades não significa multiplicar agentes de IA. A maioria dos trabalhadores será código Rust determinístico, executado sem consumir tokens. Modelos serão convocados quando houver interpretação, planejamento ou julgamento semântico que realmente exija IA.

## Regras arquiteturais

1. O núcleo coordena; módulos executam tarefas delimitadas.
2. Módulos comunicam-se por contratos tipados e resultados estruturados.
3. Toda tarefa declara custo aproximado, classe de recurso, prioridade, dependências, cancelabilidade, idempotência e evidências esperadas.
4. Concorrência é limitada e adaptativa. Nunca criar uma tarefa ilimitada por arquivo.
5. Operações de CPU, I/O e rede têm limites separados. Operações síncronas/SQLite não bloqueiam threads async.
6. Escritas concorrentes no mesmo SQLite são serializadas; leituras podem aproveitar WAL quando apropriado.
7. O estado de tarefas importantes é persistido para retomada após falha ou reinício.
8. Falhas são isoladas por tarefa; dependências bloqueadas não são declaradas concluídas.
9. Módulos não declaram sucesso sem evidências verificáveis.
10. O perfil padrão prioriza memória baixa e responsividade, não throughput máximo.

## Organização de diretórios desejada

A migração será incremental, sem uma grande reescrita e sem quebrar as rotas atuais de uma só vez.

    src/
      main.rs
      core/
        orchestrator.rs       # coordenação e ciclo de vida
        scheduler.rs          # fila, prioridades e dependências
        task.rs               # estados e contratos de tarefa
        resource_budget.rs    # limites adaptativos de CPU/RAM/concurrency
        registry.rs           # registro de módulos e capacidades
      domain/
        contracts/            # tipos compartilhados e versões de contratos
        errors.rs
        evidence.rs
      modules/
        providers/             # catálogo, adaptadores, roteamento e saúde
        workspace/             # leitura, busca, patch e permissões
        git/                   # inspeção e histórico Git
        code_index/            # catálogo de arquivos e símbolos
        relations/             # árvore, grafo e dependências
        context/               # recuperação e montagem de contexto
        validation/            # fmt, check, testes e QA
        watcher/               # observação incremental de arquivos
        learning/              # métricas operacionais e estratégias
      storage/
        mod.rs
        sqlite/
          connection.rs
          migrations.rs
          repositories/
          writer.rs
      api/
        mod.rs
        http/
          routes/
          handlers/
          dto/
        mcp/                   # futuro, após contratos estáveis
      telemetry/
        tracing.rs
        metrics.rs

Os módulos existentes em src/*.rs continuam válidos durante a transição. Cada migração move uma responsabilidade por vez e mantém fachadas temporárias para compatibilidade.

## Persistência: bancos e APIs separados

A pasta storage/sqlite é dona das conexões, migrações, transações e repositórios SQLite. A pasta api/http é dona das rotas HTTP, handlers e DTOs. Um handler não deve escrever SQL diretamente.

Não criar automaticamente um arquivo SQLite para cada módulo. A separação física do banco será decidida por ciclo de vida, volume, isolamento e contenção:
- grifo.sqlite3: estado operacional compartilhado, tarefas, provedores, histórico e metadados centrais enquanto o volume justificar.
- trees/*.sqlite: bancos de árvores/subprojetos existentes, preservados durante a migração.
- Índices especializados só ganham banco próprio quando houver motivo medido e plano de consistência/backup.

Cada banco tem migrações versionadas, identificadores estáveis e política de backup/restauração. Referências entre bancos usam IDs estáveis e não dependem de rowids locais.

### Concorrência SQLite

- Não compartilhar uma mesma rusqlite::Connection entre tarefas async.
- Executar operações bloqueantes via spawn_blocking ou executor dedicado.
- Começar com WAL e timeout de busy; validar em testes.
- Serializar escrita por banco com um writer/ator quando houver disputa.
- Agrupar pequenas gravações em transações.
- Nunca manter transação aberta enquanto espera rede ou modelo.
- Medir contenção antes de separar bancos.

## Orquestrador e trabalhadores em segundo plano

O scheduler recebe tarefas tipadas e constrói um DAG (grafo acíclico) quando há dependências. Tarefas independentes podem executar em paralelo.

Exemplo de solicitação "analise as mudanças do projeto":
1. git_status e git_diff podem rodar em paralelo.
2. file_catalog_update pode atualizar arquivos alterados em paralelo com a inspeção Git, respeitando limites de I/O.
3. symbol_index_update depende do catálogo atualizado apenas para arquivos alterados.
4. impact_analysis depende do diff e do índice de símbolos.
5. context_assembly reúne somente os resultados relevantes.
6. O modelo interpreta os resultados e propõe próximos passos.
7. validation roda somente quando houver alteração que precise ser validada.

### Classes de tarefa

- I/O leve: leitura de metadados, Git e descoberta de arquivos.
- I/O pesado: leitura de conteúdo, varreduras e acesso a bancos.
- CPU: parsing, hash, análise e indexação.
- Rede: provedores, catálogos e chamadas de modelo.
- Validação: comandos de projeto explicitamente permitidos.

Cada classe terá limites próprios. No perfil econômico inicial, tarefas CPU pesadas serão conservadoras e o número total de tarefas simultâneas será pequeno. O usuário poderá ajustar o perfil posteriormente.

### Estados persistentes

queued → ready → running → succeeded | failed | cancelled

Estados adicionais como blocked, retry_wait e needs_approval serão usados quando necessários. Cada execução registra tentativa, horários, dependências, resultado resumido, erro e evidências. Retomada só repete automaticamente tarefas idempotentes ou com chave de idempotência; efeitos colaterais exigem reconciliação.

### Cancelamento, deduplicação e backpressure

- Cancelar tarefas filhas quando o objetivo for cancelado, respeitando tarefas já em fase crítica.
- Deduplicar atualizações de índice pelo projeto/caminho/hash.
- Coalescer eventos repetidos do observador de arquivos.
- Limitar filas e rejeitar/adiar novos trabalhos quando o sistema estiver sobrecarregado.
- Permitir prioridade interativa acima de tarefas de manutenção.
- Pausar trabalhos de fundo quando memória ou CPU estiverem sob pressão.

## Bibliotecas e adoção gradual

As bibliotecas abaixo são escolhas propostas. Só entram no Cargo.toml quando a etapa que as usa estiver pronta, com versão compatível, teste e justificativa. Evitar dependências decorativas.

| Biblioteca | Uso planejado | Fase |
|---|---|---|
| tree-sitter e gramáticas específicas | Parser incremental e multi-linguagem para arquivos/símbolos | Índice de código |
| syn | Análise sintática Rust mais precisa que o parser lexical atual | Índice Rust |
| petgraph | Algoritmos de grafo, caminhos, ciclos e impacto | Relações/impacto |
| notify | Eventos de sistema de arquivos para atualização incremental | Observador |
| SQLite FTS5 | Busca textual local em documentação, decisões e descrições | Contexto/memória |
| tracing | Logs estruturados, spans e diagnóstico de tarefas | Fundação operacional |
| schemars | Esquemas JSON para contratos e ferramentas, se necessário | Contratos/API |
| MCP SDK compatível | Expor ferramentas depois de estabilizar os contratos | Integração futura |

Tree-sitter e syn são complementares: Tree-sitter atende múltiplas linguagens; syn aprofunda Rust. Petgraph não substitui a persistência das relações; fornece algoritmos sobre os dados recuperados. FTS5 não substitui o grafo. Notify é um sinal para reindexação, não a fonte definitiva da verdade: hashes e varreduras de reconciliação continuam necessários.

## Módulos e responsabilidades

### Núcleo
Receber objetivos, criar plano de tarefas e acompanhar estados; aplicar permissões, prioridades e orçamento de recursos; resolver dependências, cancelamento, retomada e consolidação. Não conter lógica específica de Git, parsing, SQL de domínio ou protocolos de provedores.

### Provedores
Registry, catálogo, adaptadores, roteamento, fallback seguro, saúde e cotas. Uma sessão de tarefa é independente do provedor/modelo escolhido. Nunca repetir automaticamente ferramentas com efeitos colaterais após falha de modelo.

### Workspace e indexação
Catalogar arquivos por caminho, tamanho, hash e linguagem; indexar símbolos e relações incrementalmente; preservar origem/confiança e diferenciar relação inferida de confirmada; não enviar o conteúdo inteiro do projeto ao modelo.

### Contexto
Recuperar contexto por texto, símbolos, relações, Git e decisões; aplicar orçamento de tokens e priorização por relevância; retornar fontes e proveniência para auditoria.

### Validação
Executar verificações configuradas e permitidas; capturar comando, saída resumida, código de saída e duração; diferenciar "patch aplicado", "compilou", "testes passaram" e "QA concluído".

### Aprendizado operacional
Registrar latência, tokens, arquivos consultados, tentativas, falhas, testes e custo conhecido. Recomendar estratégias/modelos com base em evidências. Não treinar modelos nem alterar políticas automaticamente sem controle.

## Plano de implementação

### Etapa 0 — Segurança e baseline
- [ ] Validar o estado atual dos PRs de provedores; não empilhar mudanças não compiladas sem resolver a base.
- [ ] Executar CI e corrigir erros antes de mover módulos.
- [ ] Registrar baseline de uso de memória/CPU e tempo de inicialização.
- [ ] Adicionar tracing mínimo sem vazar prompts, chaves ou conteúdo privado.

### Etapa 1 — Separar infraestrutura
- [ ] Criar fachadas storage, api, domain e modules.
- [ ] Mover persistência SQLite para storage/sqlite, mantendo API pública compatível.
- [ ] Separar rotas/handlers/DTOs de acesso a dados.
- [ ] Introduzir migrações versionadas.
- [ ] Adicionar testes de repositório e rotas.

### Etapa 2 — Executor de tarefas
- [ ] Contratos tipados de tarefa, estado, resultado, erro e evidência.
- [ ] Scheduler limitado com prioridades, classes de recurso e cancelamento.
- [ ] Persistir tarefas e permitir retomada segura.
- [ ] Testar concorrência, falha, cancelamento, deduplicação e backpressure.

### Etapa 3 — Indexação e relações
- [ ] Catálogo incremental de arquivos.
- [ ] Tree-sitter para linguagens priorizadas.
- [ ] syn para Rust.
- [ ] petgraph para algoritmos de impacto.
- [ ] notify para eventos e reconciliação.
- [ ] FTS5 para pesquisa textual de conhecimento.

### Etapa 4 — Contexto e validação
- [ ] Motor de contexto com orçamento de tokens e proveniência.
- [ ] Execução de validações configuradas e permitidas.
- [ ] Relatório de evidências e recuperação/reversão.

### Etapa 5 — Eficiência e especialização
- [ ] Métricas de eficácia e painel de diagnóstico.
- [ ] Perfis adaptativos para máquinas modestas e máquinas maiores.
- [ ] Especialistas como módulos de software com contratos próprios, não apenas prompts.
- [ ] MCP e API externa depois de estabilizar os contratos.

## Fora do escopo atual

A API hospedada para celular, integração com VS Code/VSCodium, tradutor Rust → Kotlin e editor próprio são visão de longo prazo. Permanecem documentados no README, mas não entram nas etapas de execução atuais. Primeiro consolidar provedores/modelos, núcleo, módulos, memória, contexto e validação.

## Critérios de aceite

- O núcleo não executa trabalho especializado diretamente.
- Tarefas independentes demonstram concorrência real em testes.
- Limites impedem saturação em hardware modesto.
- O servidor continua responsivo durante indexações de fundo.
- Escritas SQLite são consistentes e não bloqueiam o runtime async.
- Uma tarefa pode ser retomada sem duplicar efeitos colaterais.
- Toda conclusão importante tem evidências e estado explícito.
- Dependências novas têm uso concreto, testes e justificativa.
- O sistema legado continua acessível durante a migração.

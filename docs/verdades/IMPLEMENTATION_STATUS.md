> **Atualização de continuidade (07/12/2026):** memória histórica externa e recuperação lexical inicial estão implementadas; confira `docs/MEMORIA-HISTORICA-E-CONTEXTO.md`. O histórico continua sendo evidência não verificada, e a expansão interativa pela IA ainda está pendente. O avatar oficial do Grifo Client foi definido/documentado; a substituição do bitmap só pode ser considerada concluída quando o arquivo final aprovado estiver versionado. Para revisão por outra IA, siga `docs/REVISAO-POR-OUTRA-IA.md`.

# Status de implementação

> **Atualização de continuidade (06/12/2026):** este arquivo contém registros históricos de etapas anteriores e algumas tabelas abaixo podem anteceder integrações posteriores. Para o estado atual do snapshot, consulte primeiro [AI-HANDOFF.md](AI-HANDOFF.md) e confira o HEAD/CI. Desde os registros antigos, foram integrados os módulos de cadastro/descoberta e roteamento multi-provedor (PRs #2, #3 e #11), arquitetura modular e executor/persistência de tarefas (PRs #4, #5, #8 e #9), dados locais (PR #6), Gerenciador de Projetos (PR #10) e correções associadas. O PR #11 ativou roteamento em runtime, mas **não** implementou fallback automático entre provedores, métricas reais de cotas/uso ou seleção dinâmica pelo catálogo. No snapshot de referência, o CI da main associado ao PR #11 passou; confirme sempre o resultado do commit que estiver sendo usado.

> **Atualização de continuidade (07/12/2026):** a etapa atual adicionou captura de artefatos observados pelo runner, hashes antes/depois, pré-verificação na retomada, Context Builder inicial baseado em tarefa/histórico/missões/artefatos e handoffs versionados (`/handoff`, `/handoffs`, `/continuar`). Isso não é monitoramento universal: só cobre operações mediadas pelas ferramentas observadas e arquivos regulares dentro do workspace, dentro do limite de captura. Integração dinâmica com Árvore/Git/índice de símbolos e validação por critério de aceitação continuam pendentes. CI deve ser conferido no HEAD atual; ainda não foi feito E2E manual com provedor/modelo real.

Legenda: **Código** = existe no repositório · **Testado** = executado com evidência · **NÃO EXECUTADO** = ninguém rodou.

## Resumo honesto

A execução #43 do GitHub Actions concluiu com sucesso em 06/12/2026: `cargo fmt --all -- --check`, `cargo check --locked` e `cargo test --locked`. O código Git/SQLite desta etapa estava incluído nesse snapshot. Os quatro testes unitários existentes passaram. Ainda faltam testes específicos de integração Git/SQLite e HTTP; compilação bem-sucedida não substitui esses testes de comportamento. O frontend foi testado em navegador automatizado contra um **servidor de teste em Python** que imita a API usando o mesmo SQL do `tree.rs`, não contra o backend Rust real.

## Tabela

| Item | Código | Testado | Observação |
|---|---|---|---|
| Servidor Axum, rotas, estáticos | Sim | NÃO EXECUTADO | |
| Chat com ferramentas (runner/yoagent) | Sim | NÃO EXECUTADO | Herdado do repositório; só a criação do `ModelConfig` mudou |
| Histórico SQLite | Sim | NÃO EXECUTADO | Inalterado |
| Fontes de modelo (6 + genérica) | Sim | Só a tela de configuração | Nenhum provedor foi testado com servidor real |
| Teste de conexão por fonte | Sim | NÃO EXECUTADO | Claude usa cabeçalhos `x-api-key` e `anthropic-version` |
| Árvore: salvar/carregar/renomear/excluir | Sim | Parcial (SQL e UI via servidor de teste) | Rust NÃO EXECUTADO |
| Varredura de pasta + numeração § | Sim | NÃO EXECUTADO | Preserva nós existentes (só atualiza `parent_id`) |
| Análise de funções pela IA (em partes) | Sim | Só o lado web, com resposta simulada | Chamada real à IA e `llm.rs`: NÃO EXECUTADO |
| Manifesto e `SendSqlite` (prompt) | Sim | Só o botão e o preenchimento do chat | Montagem do texto no Rust: NÃO EXECUTADO |
| Importar/gerar estrutura `.txt` | Sim | Sim (navegador, exemplo do usuário) | Lógica em JavaScript |
| `/editar` + `/aplicar` + `/api/fs/write` | Sim | NÃO EXECUTADO | |
| Bloqueio de `../` e symlinks | Herdado | NÃO EXECUTADO | |
| Handoff de tarefas | Sim | CI | Snapshots versionados de TaskSpec, histórico, missões e artefatos; retomada por `/continuar`. E2E real ainda não executado |
| Mascarados / Professores / Orquestrador | **Não** | — | Planejados |
| Grifo Bridge (VS Code/VSCodium), MCP | **Não** | — | Planejados |
| Autenticação das rotas | **Não** | — | Só `127.0.0.1` |
| Registro de origem/data na Árvore | **Não** | — | Planejado |
| Alternância Árvore/Grafo e layout por conexões | Sim | NÃO EXECUTADO | Layout visual temporário; não cria banco nem altera a hierarquia salva |
| Destaque de relações de entrada/saída | Sim | NÃO EXECUTADO | Realça nós e setas ligados ao item selecionado |

## Alterações recentes

A interface da Árvore agora possui uma visão de grafo, com organização temporária dos nós pelas conexões existentes, alternância de volta para a disposição anterior e realce das relações de entrada e saída. A relação simétrica `coexists` é considerada nos dois sentidos. O layout do grafo não é gravado como nova hierarquia nem cria outro banco.

## Verificações realizadas

`node --check` em todos os `.js`; navegador automatizado (Playwright) nas telas de Árvore, painel do item, importação `.txt`, `SendSqlite` e configurações; conferência estática de chaves/parênteses nos `.rs`; busca de segredos e de referências ao `_antigos` no frontend.


## Workspace — ferramentas integradas (06/12/2026)

| Item | Código | Testado | Observação |
|---|---|---|---|
| `GET /api/fs/read-range` | Sim | NÃO EXECUTADO | Lê intervalo de linhas; limite de 200 KB e até 501 linhas por chamada. |
| `POST /api/fs/patch` | Sim | NÃO EXECUTADO | Exige `write: true`, SHA-256 atual e correspondência literal única; cria backup, revalida hash e preserva permissões. |
| Busca semântica de símbolos e indexação incremental | Não | — | Roadmap. |
| Ferramenta `read_range` no runner | Sim | NÃO EXECUTADO | Disponível quando as ferramentas de leitura estão ativadas; limita leitura a 501 linhas e 200 KB; também devolve o SHA-256 do arquivo inteiro para o patch concorrente. |
| Ferramenta `patch_file` no runner | Sim | NÃO EXECUTADO | Disponível quando escrita está ativada; exige SHA-256 fornecido por `read_range`, trecho literal único, backup e revalidação antes de substituir. |
| Catálogo central multi-banco e contratos entre módulos | Não | — | Decisão arquitetural documentada; implementação futura. |

**Importante:** `read_range` e `patch_file` foram adicionadas ao conjunto de ferramentas que o runner apresenta e executa pelo mecanismo de ferramentas existente. A rota HTTP de patch também exige SHA-256. Foram adicionados testes unitários para substituição única, recusa de trechos ausentes/ambíguos, intervalo de linhas e hash. Foi criado GitHub Actions em `.github/workflows/rust.yml` para executar `cargo fmt --all -- --check`, `cargo check --locked` e `cargo test --locked`. A criação do workflow não prova que ele passou: aguarde a execução e confira o resultado. Ainda não houve teste HTTP real nem integração com Llamafile/Ollama.


## Git — inspeção inicial (06/12/2026)

| Item | Código | Testado | Observação |
|---|---|---|---|
| Módulo `src/git.rs` | Sim | Compilado CI #43 | Inspeção Git e sincronização de metadados; sem shell. Testes de comportamento pendentes. |
| Ferramenta `git_inspect` no runner | Sim | Compilado CI #43 | Status, diff, diff staged, diff completo, histórico e branches. Teste de execução real pendente. |
| Rotas `GET /api/git/{operation}` | Sim | Compilado CI #43 | Rejeita repositórios cuja raiz não seja exatamente a pasta autorizada. Testes HTTP pendentes. |
| Commit/checkpoint aprovado | Não | — | Próxima etapa; exige diff e aprovação explícita. |

A integração não executa `add`, `commit`, `reset`, `clean`, `pull`, `push` ou comandos arbitrários. Requer Git instalado no sistema. A saída é limitada a 20.000 caracteres e o histórico a 30 commits.


**Validação CI — execução #23:** `cargo fmt --all` + `cargo fmt --all -- --check`, `cargo check` e `cargo test` concluíram com sucesso. A checagem revelou a dependência transitiva `const-oid`, adicionada ao `Cargo.lock`. O workflow foi então endurecido para `cargo check --locked` e `cargo test --locked`; a nova execução ainda precisa confirmar essa validação reproduzível.


## Memória histórica Git/SQLite — 06/12/2026

| Item | Código | Testado | Observação |
|---|---|---|---|
| Tabelas `git_repositories`, `git_commits`, `git_commit_files` | Sim | Compilado CI #43 | Metadados e relações; sem cópia dos conteúdos dos arquivos. Teste SQL de integração pendente. |
| `git_sync_history` / `POST /api/git/sync` | Sim | Compilado CI #43 | Indexa até 100 commits recentes com upsert no SQLite. Teste em repositório temporário pendente. |
| `git_history_search` / `GET /api/git/history` | Sim | Compilado CI #43 | Pesquisa assunto, autor e caminho dos arquivos indexados. Testes de consulta pendentes. |
| Relação commit ↔ arquivos | Sim | NÃO EXECUTADO | Arquivos são lidos do Git com `diff-tree`; nomes são separados por NUL. |

A sincronização não modifica arquivos, branches ou commits. A busca consulta apenas o histórico já indexado; sincronize novamente após novos commits. A identidade do repositório é derivada do caminho canônico local, portanto mover o projeto cria uma identidade de índice separada. Ainda faltam testes de integração Git/SQLite e HTTP.


## Mapa de impacto Git + Árvore — 06/12/2026

A execução #50 do GitHub Actions concluiu com sucesso no commit `02c18157447f8bc0795d5504afe0a26c2e9d1069`: formatação Rust, compilação com dependências bloqueadas e testes existentes passaram. Isso valida a compilação desta implementação, mas ainda não comprova a correspondência em bancos reais.

| Item | Código | Testado | Observação |
|---|---|---|---|
| `src/knowledge.rs` | Sim | Compilado CI #50 | Cruza caminhos dos commits indexados com nós dos bancos `trees/*.sqlite`; retorna funções e relações de entrada/saída já cadastradas. |
| Ferramenta `git_tree_impact` | Sim | Compilado CI #50 | Disponível ao modelo no runner quando as ferramentas estão habilitadas. |
| `GET /api/git/impact` | Sim | Compilado CI #50 | Consulta sob demanda, somente leitura. |
| Correspondência commit/arquivo/nó/função | Sim | NÃO EXECUTADO | Correspondência por caminho canônico exato; não identifica ainda quais funções foram efetivamente alteradas. |

A consulta depende de histórico Git previamente sincronizado e de caminhos já cadastrados na Árvore. Limites: até 30 commits por consulta e 80 resultados. O mapa não infere chamadas nem dependências ausentes: apenas expõe as relações existentes no grafo. Ainda faltam testes automatizados com repositório e bancos de árvore temporários, além de teste HTTP real.


## Índice de símbolos Rust — 06/12/2026

A execução #63 do GitHub Actions concluiu com sucesso no commit `a9379046f8d3677c9134851079094402d5bf85b0`: `cargo fmt --all -- --check`, `cargo check --locked` e `cargo test --locked` passaram. Os novos testes unitários do parser foram incluídos nessa execução. Isso valida compilação e testes unitários, mas não substitui teste de indexação em um projeto real ou teste HTTP do servidor.

| Item | Código | Testado | Observação |
|---|---|---|---|
| `src/symbols.rs` | Sim | CI #63 aprovado | Indexa declarações e referências de chamadas Rust em `grifo.sqlite3`. |
| `symbol_index` / symbol_impact` | Sim | Aguardando CI | Ferramentas disponíveis ao runner. |
| `POST /api/symbols/index` | Sim | CI #63 aprovado (compilação) | Reindexação sob demanda. |
| `GET /api/symbols/impact` | Sim | CI #63 aprovado (compilação) | Mostra símbolos do arquivo e chamadores externos por nome. |
| Testes unitários do parser | Sim | CI #63 aprovado | Testa declarações, spans e exclusão de comentários/strings. |

Limitações: somente Rust; parser lexical conservador, não resolve namespaces, traits, métodos homônimos, macros ou dispatch dinâmico. Referências por nome podem ser ambíguas. O índice precisa ser atualizado após alterações. Ainda não relaciona linhas alteradas de um commit aos símbolos efetivamente modificados.


## Diff Git ligado a símbolos Rust — 06/12/2026

| Item | Código | Testado | Observação |
|---|---|---|---|
| symbols::changed_symbols | Sim | Aguardando CI | Cruza hunks novos/modificados de HEAD^..HEAD com intervalos do índice atual. |
| git_changed_symbols | Sim | Aguardando CI | Ferramenta do agente por caminho .rs. |
| GET /api/symbols/changed | Sim | Aguardando CI | Endpoint de consulta por caminho. |

Escopo deliberado: somente o último commit, somente linhas novas/modificadas e somente símbolos presentes no índice atual. Execute symbol_index após atualizar o projeto para o HEAD. Remoções puras e símbolos excluídos não aparecem; a resolução de chamadores permanece aproximada por nome. CI e testes de integração pendentes.


## Orquestração multi-provedor — fundação inicial

| Item | Código | Testado | Observação |
|---|---|---|---|
| src/providers.rs | Sim | Aguardando CI | Tipos de provedor, nível de acesso, saúde, capacidades, requisitos e política de roteamento. |
| rank_candidates | Sim | Testes unitários adicionados; CI pendente | Ordenação determinística, gratuita-primeiro, exclusão de pagos por padrão, capacidades desconhecidas e indisponibilidade. |
| Integração com runner e persistência | Não | — | Próxima fase; o runner ainda usa uma única configuração ativa. |
| Cadastro simultâneo, painel, cotas e fallback | Não | — | Planejado em docs/PROVIDER-ORCHESTRATION.md. |

Esta entrega é somente a fundação de domínio. Não afirma que o Grifo já alterna provedores, consulta cotas ou seleciona modelos em conversas. A configuração legada permanece intacta nesta etapa.


## Cadastro multi-provedor — primeira etapa

| Item | Código | Testado | Observação |
|---|---|---|---|
| Tabela provider_connections | Sim | Aguardando CI | Armazena metadados não secretos no SQLite existente. |
| GET /api/providers | Sim | Aguardando CI | Lista conexões e apenas informa api_key_set. |
| POST /api/providers | Sim | Aguardando CI | Cria/atualiza conexão; chave vazia mantém segredo anterior. |
| DELETE /api/providers/{id} | Sim | Aguardando CI | Remove conexão e segredo associado. |
| grifo-secrets.json | Sim | Aguardando CI | Segredos fora do SQLite, arquivo ignorado pelo Git e modo 0600 em Unix. |
| Runner e catálogo de modelos | Não | — | Próxima fase; conexões ainda não são usadas para executar chat. |

Limitações: ainda não há UI para gerenciar as conexões, descoberta automática de modelos, verificação real de plano/cota, armazenamento via keyring do sistema, auditoria de alterações nem transação única entre SQLite e arquivo de segredos. O campo access_tier é configurado pelo usuário e não comprova gratuidade.


## Arquitetura modular — documentação inicial (06/12/2026)

| Item | Código | Testado | Observação |
|---|---|---|---|
| docs/ARQUITETURA-MODULAR.md | Sim | Revisão documental | Define núcleo coordenador, módulos especializados, diretórios-alvo, concorrência limitada, persistência SQLite, bibliotecas e etapas de migração. |
| Scheduler concorrente | Não | — | Planejado; ainda não implementado. |
| Migração storage/sqlite e api/http | Não | — | Planejada; os módulos existentes continuam na estrutura atual. |
| Tree-sitter, syn, petgraph, notify, FTS5 e tracing | Não integrados | — | Dependências serão adotadas junto de implementações e testes concretos. |

Esta entrega registra a decisão arquitetural e o plano. Não declara que o núcleo modular, scheduler, paralelismo ou novas bibliotecas já estejam funcionando.


## Executor modular — primeira implementação (06/12/2026)

| Item | Código | Testes adicionados | Observação |
|---|---|---|---|
| core/task.rs | Sim | — | Classes, estados e snapshots de tarefas. |
| core/resource_budget.rs | Sim | — | Perfil econômico: até 2 I/O, 1 CPU, 1 rede; filas limitadas. |
| core/scheduler.rs | Sim | Teste async de conclusão, persistência e paralelismo | Filas por classe, workers, recuperação de tarefas pendentes e consulta histórica. |
| modules/workspace/inventory.rs | Sim | Teste de exclusão de target | Primeira tarefa real; inventário limitado da pasta autorizada. |
| API /api/tasks e /api/tasks/{id} | Sim | Aguardando CI | Submissão HTTP 202, listagem e consulta persistente. |

`GrifoAgente/tasks.sqlite3` persiste payloads, estados, resultados e evidências. Tarefas queued/running são recuperadas na inicialização e reenfileiradas quando o handler está registrado. Limitações: sem cancelamento, DAG, deduplicação, prioridades ou adaptação por pressão real de RAM. Apenas workspace.inventory está registrado. A retomada pode repetir tarefas com efeitos externos; handlers desse tipo precisam ser idempotentes ou ter deduplicação antes de ativar recuperação automática. Ainda não foram adicionadas as bibliotecas Tree-sitter, syn, petgraph, notify, FTS5, tracing ou schemars; a adoção continua vinculada às etapas específicas.


## Grifo Sentinela — primeira implementação

- Diário SQLite de missões do modo com ferramentas e eventos executados pelo runner.
- Campos sensíveis e trechos de conteúdo/código nos argumentos são omitidos; respostas brutas das ferramentas não são duplicadas no diário.
- Endpoint OpenAI-compatible local, desativado por padrão e restrito a localhost/loopback.
- Botão na interface para ligar/desligar o Sentinela e módulo Rust `llama_runtime` que inicia/encerra o executável `llama-server` do llama.cpp quando gerenciado pelo Grifo.
- Descoberta automática de um arquivo `.gguf` na pasta `guf/`; os pesos são locais, ignorados pelo Git e não são baixados automaticamente. Requer instalação externa do llama.cpp com `llama-server` no PATH.
- Análise sob demanda via API OpenAI-compatible; propostas precisam citar IDs de eventos existentes, tipo permitido e confiança entre 0 e 1.
- Propostas ficam pendentes de revisão; não são aplicadas automaticamente à Árvore ou à memória.
- Rotas: GET/PUT `/api/sentinel/settings`; GET `/api/sentinel/missions`; GET `/api/sentinel/missions/{id}/events`; POST `/api/sentinel/missions/{id}/analyze`; GET `/api/sentinel/proposals`.
- Limite: observa somente ferramentas mediadas pelo runner. A integração do processo ainda precisa de teste manual com llama-server e um GGUF real; CI/compilação não comprova inferência no hardware do usuário.


## Sistema — leitura textual em streaming (10/12/2026)

O módulo `system::filesystem` agora oferece `read_text_page_streaming`: percorre arquivos em blocos de 64 KiB, conta linhas totais e mantém apenas a linha selecionada e a página na memória. O limite atual é 50 MB por arquivo, 64 KiB por página e 16 KiB por linha; linhas maiores e páginas que excedem o orçamento são sinalizadas como truncadas. O cancelamento é consultado entre blocos.

A ferramenta `read_file` da Single IA usa esse leitor para arquivos textuais regulares. A execução bloqueante ocorre em `spawn_blocking`; imagens continuam usando o leitor especializado do Yoagent. A leitura textual pequena também passou pelo mesmo caminho streaming, evitando duas implementações de paginação no Sistema.

**Validação:** GitHub Actions execução 129, commit `0781e4e92d103e8d32c4d4b952b485294ef3ceee`: `cargo fmt --all -- --check`, `cargo check --all-targets` e `cargo test --all-targets` passaram; 151 testes passaram, nenhum falhou. Isso valida compilação e testes automatizados, não substitui teste manual com um provedor real.

**Limites conhecidos:** o leitor percorre o arquivo até o fim para informar a contagem total de linhas, mesmo depois de coletar a página. O limite de 50 MB impede varreduras sem teto. A integração da ferramenta `read_file` ainda não possui teste E2E com modelo real; imagens permanecem no adaptador legado.

## Armazenamento por propriedade — decisão arquitetural (10/12/2026)

| Escopo | Localização | Conteúdo |
|---|---|---|
| Instalação/área de dados do GrifoAgente | Área interna do próprio Grifo | Bancos e arquivos necessários ao funcionamento geral: configurações internas, provedores, histórico geral, tarefas e registros internos da Sentinela. |
| Projeto selecionado — dados estruturais | `<raiz-do-projeto>/GrifoAgenteProjeto/ArquivosSqlite/` | A pasta `GrifoAgenteProjeto/` identifica os dados auxiliares estruturais pertencentes àquele projeto; `ArquivosSqlite/` contém os bancos específicos, incluindo informações do projeto, árvore (`Tree.sqlite`), arquivos, funções, caminhos, símbolos, índices e relações. |
| Projeto selecionado — documentos do Grifo | `<raiz-do-projeto>/GrifoAgenteDocumentos/` | Documentos e materiais de referência do Grifo referentes ao projeto, separados dos bancos e da documentação-fonte do próprio projeto. |
| Histórico do projeto | `~/Documentos/GrifoAgenteDocumentos/nome-do-projeto/` | Histórico do projeto, separado dos dados estruturais e dos documentos auxiliares mantidos na raiz do projeto. |

**Regra:** o Grifo guarda o que pertence ao Grifo; o projeto guarda o que pertence ao projeto. Na raiz de cada projeto escolhido, o Grifo utiliza `GrifoAgenteProjeto/ArquivosSqlite/` para os bancos estruturais e `GrifoAgenteDocumentos/` para documentos auxiliares do Grifo referentes àquele projeto. A documentação-fonte do projeto continua em suas próprias pastas, como `docs/`. O histórico fica em `~/Documentos/GrifoAgenteDocumentos/nome-do-projeto/`. A árvore e os índices estruturais não devem ficar misturados nos bancos internos globais do Grifo. O Sistema deve centralizar a resolução dos caminhos. A estrutura detalhada e as regras de ciclo de vida estão em [ARCHITECTURE.md](ARCHITECTURE.md#separação-de-armazenamento-grifo-e-projetos).

**Status honesto:** decisão documentada; implementação e migração dos caminhos ainda precisam ser verificadas no código. Não mover nem recriar bancos existentes automaticamente. Uma futura migração deve ser explícita, com backup e preservação dos dados.



**Nomes das pastas:** `GrifoAgenteProjeto/` identifica os dados estruturais e bancos SQLite do projeto; `GrifoAgenteDocumentos/` identifica os documentos auxiliares do Grifo relacionados ao projeto e também nomeia a pasta-base do histórico em `~/Documentos/`. A intenção é deixar cada responsabilidade explícita e reduzir a chance de uma IA confundir dados internos do programa, dados estruturais do projeto e documentos/histórico. Essas pastas são distintas da documentação-fonte que pertence ao próprio projeto.

# Diagnóstico técnico e registro de falhas — Grifo Agent

**Data da auditoria:** 2026-12-08  
**Repositório:** `Izeraa/GrifoAgente`  
**Branch examinada:** `main`  
**Commit de referência:** `05f6b1c78d0836066a3cc443e74a84980c3e78e4`  
**Objetivo:** registrar os problemas, riscos e divergências encontrados na leitura do repositório, antes de iniciar novas alterações funcionais.

> Este documento é um diagnóstico estático do código e da documentação presentes no commit indicado. Ele não representa uma execução completa do aplicativo nem substitui testes de integração com modelos, bancos reais e workspaces de usuário. Os itens abaixo devem ser tratados como achados a confirmar/corrigir, não como afirmação de que todos já produziram perda ou falha em produção.

---

## 1. Resumo executivo

O Grifo Agent já possui uma base considerável: backend Rust com Axum e Tokio, runner de agente, ferramentas de workspace, múltiplos provedores cadastráveis, persistência SQLite, tarefas, scheduler, memória histórica, índices lógicos, Árvore de Conhecimento, inventário de projetos, símbolos, Git e Sentinela.

O principal risco nesta fase não é a ausência de módulos, mas a consistência entre eles. Foram identificados pontos em que:

- uma resposta de IA pode ser interpretada como ausência de conhecimento e substituir dados existentes;
- tarefas podem recuperar contexto de um workspace diferente daquele em que foram criadas;
- os caminhos de execução e recuperação contextual não são uniformes;
- a camada de provedores ainda trata APIs distintas como se fossem intercambiáveis;
- migração, backup e modo degradado precisam de validação adicional;
- documentação e CI não refletem ainda um estado plenamente validado do código.

**Nenhum código funcional foi alterado como parte desta auditoria.**

## 2. Achados prioritários

### GFA-001 — CI bloqueada por formatação Rust

**Severidade:** Alta  
**Área:** Integração contínua / qualidade

A execução de CI associada ao commit de referência falhou na etapa:

```bash
cargo fmt --all -- --check
```

O log reporta diferenças de formatação em arquivos Rust. Como a etapa falhou, as etapas posteriores de compilação e testes não foram executadas naquela execução.

**Impacto**
- O estado de compilação e dos testes do commit não foi demonstrado por essa execução.
- A CI não oferece atualmente uma confirmação verde para servir como referência segura antes de novas mudanças.

**Ação recomendada**
1. Aplicar `cargo fmt --all`.
2. Executar `cargo check` ou `cargo build`.
3. Executar `cargo test`.
4. Reexecutar a CI e registrar o resultado.

**Limite do achado:** falha de formatação não prova, por si só, erro de compilação ou defeito funcional.

### GFA-002 — Resposta vazia/inválida da análise pode apagar funções da Árvore

**Severidade:** Crítica para integridade do conhecimento  
**Área:** `src/tree.rs` — `apply_analysis()`

O fluxo atual interpreta a resposta da análise e substitui o conjunto de funções armazenado para o nó. A implementação pode remover as funções existentes antes de garantir que a resposta recebida seja válida e completa.

A instrução do sistema para o modelo estabelece `(nenhuma função)` como resposta explícita quando não houver funções. Isso precisa ser distinguido de resposta vazia, erro de provedor, texto inesperado ou resposta truncada.

**Impacto**
- Uma falha de comunicação ou resposta malformada pode ser confundida com uma análise válida sem funções.
- Informações anteriormente persistidas podem ser perdidas.
- O resultado da análise pode divergir do que a interface exibe ou do que o manifesto disponibiliza.

**Ação recomendada**
1. Separar parsing e validação da persistência.
2. Fazer o parser retornar um resultado explícito de sucesso ou erro.
3. Tratar `(nenhuma função)` como confirmação válida de lista vazia.
4. Tratar resposta vazia, inválida, incompleta ou erro do provedor como falha, preservando o estado anterior.
5. Persistir a substituição somente após validar a resposta completa, em transação SQLite.
6. Em análise dividida em partes, validar o conjunto de respostas antes de atualizar a memória.

**Testes necessários**
- lista válida de funções;
- marcador explícito de nenhuma função;
- resposta vazia;
- resposta sem formato reconhecível;
- resposta truncada;
- partes múltiplas com funções em algumas partes e marcador vazio em outras;
- falha durante a persistência;
- preservação do estado anterior em todos os cenários inválidos.

### GFA-003 — Tarefa não possui vínculo persistente suficiente com o workspace de origem

**Severidade:** Alta  
**Área:** `src/task_intelligence.rs`, `src/server.rs`, armazenamento de tarefas

A recuperação contextual utiliza o workspace configurado no momento da execução/continuação. O modelo de tarefa não registra de forma suficiente uma identidade persistente do workspace/projeto que originou a tarefa.

Além disso, a recuperação dos mapas da Árvore pode percorrer mapas cadastrados globalmente sem filtrar primeiro pelo workspace da tarefa.

**Impacto**
- Uma tarefa retomada depois de trocar o workspace pode receber contexto de outro projeto.
- Mapas de árvores e informações de projetos diferentes podem entrar no mesmo pacote contextual.
- A IA pode receber instruções, símbolos ou funções de um projeto que não corresponde ao trabalho atual.

**Ação recomendada**
1. Associar cada tarefa a um identificador estável de workspace/projeto.
2. Persistir o caminho canônico e, quando aplicável, uma identidade/hash do workspace.
3. Filtrar árvores, símbolos, Git, inventário e histórico pelo escopo da tarefa.
4. Definir comportamento explícito quando o workspace original não estiver disponível.
5. Evitar fallback silencioso para o workspace atualmente selecionado.

**Testes necessários**
- duas tarefas em workspaces diferentes;
- alternância do workspace ativo entre criação e retomada;
- mapas de Árvore de projetos distintos;
- workspace removido ou movido;
- retomada sem contaminação cruzada.

### GFA-004 — Fluxos de criação e retomada de tarefas montam contexto de forma diferente

**Severidade:** Alta  
**Área:** `src/server.rs`, `src/task_intelligence.rs`

A criação de tarefa e o fluxo de continuação/handoff não utilizam exatamente o mesmo caminho de montagem contextual. O endpoint de criação de tarefa monta inicialmente um pacote básico, enquanto os fluxos de continuação e handoff utilizam recuperação contextual mais ampla.

**Impacto**
- A primeira execução pode começar com menos contexto do que uma retomada posterior.
- O comportamento da IA pode variar conforme a rota utilizada, mesmo para a mesma tarefa.
- O pacote de contexto pode não conter as mesmas fontes ou evidências em cada etapa do ciclo de vida.

**Ação recomendada**
- Centralizar a montagem do contexto em um serviço único, parametrizado pelo estado e objetivo da tarefa.
- Fazer criação, continuação, handoff e retomada chamarem esse serviço.
- Registrar no pacote quais fontes foram consultadas e quais foram omitidas.

### GFA-005 — Adaptadores de provedores não estão suficientemente separados por protocolo

**Severidade:** Alta  
**Área:** `src/runner.rs`, `src/providers.rs`, `src/provider_runtime.rs`, `src/provider_catalog.rs`

O cadastro de provedores e a seleção de modelos existem, mas o caminho de geração do runner utiliza um formato genérico compatível com OpenAI, incluindo o padrão `/chat/completions` e autenticação Bearer.

Esse padrão não é universal. A API nativa Anthropic, por exemplo, possui endpoint, cabeçalhos e estrutura de requisição/resposta próprios. A presença de um provedor no catálogo ou o sucesso de uma verificação genérica de conexão não comprova que sua geração esteja corretamente implementada.

**Impacto**
- Provedores não compatíveis podem falhar na geração mesmo estando cadastrados.
- Erros de autenticação, endpoint ou parsing podem ser confundidos com indisponibilidade do modelo.
- Recursos específicos de cada API podem ficar inacessíveis ou ser interpretados incorretamente.

**Ação recomendada**
1. Criar adaptadores por protocolo/API, em vez de presumir compatibilidade universal.
2. Separar capacidades comuns de detalhes específicos de transporte.
3. Implementar autenticação, cabeçalhos, payloads e parsing conforme a documentação de cada provedor.
4. Distinguir teste de conectividade de teste real de geração.
5. Criar testes com respostas simuladas e testes de integração opcionais por provedor.

### GFA-006 — Validação de URL local baseada em prefixo textual

**Severidade:** Alta  
**Área:** configuração de provedores / segurança de rede

A validação legada de URLs locais utiliza comparação textual por prefixo para identificar endereços como `localhost`. Essa abordagem não equivale à validação do hostname real.

**Impacto**
- Um endereço cujo texto apenas começa com o prefixo esperado pode ser confundido com loopback.
- A política que permite HTTP sem TLS para serviços locais pode ser aplicada a um host remoto.
- Chaves de API podem ser enviadas a um destino não pretendido se a validação confiar nessa classificação.

**Ação recomendada**
- Fazer parsing da URL com biblioteca apropriada.
- Validar esquema, hostname e porta separadamente.
- Reconhecer loopback por endereço IP/hostname exato, incluindo IPv4 e IPv6.
- Aplicar política explícita para HTTP, HTTPS e destinos privados.
- Não tratar prefixos como prova de que um destino é local.

### GFA-007 — Modo degradado de armazenamento não bloqueia necessariamente recriação de banco vazio

**Severidade:** Alta para integridade de dados  
**Área:** `src/storage/backup.rs`, inicialização e conexões SQLite

A estratégia recente de backup/migração prevê modo degradado quando não é possível garantir backup seguro. Entretanto, a proteção não está centralizada em uma fábrica de conexões que impeça todas as rotas de abrir/criar bancos depois da falha.

**Impacto**
- Uma operação posterior pode criar um banco vazio no caminho esperado.
- O aplicativo pode aparentar estar funcionando, mas consultar um banco recém-criado em vez do banco original.
- O usuário pode interpretar ausência de dados como perda ou apagamento do histórico.

**Ação recomendada**
1. Centralizar abertura/criação de bancos em uma camada de conexão controlada.
2. Propagar estado de armazenamento degradado para todos os módulos.
3. Bloquear criação, migração e escrita quando a integridade não estiver garantida.
4. Permitir leitura somente quando for comprovadamente segura.
5. Exibir erro explícito e preservar os arquivos originais.

### GFA-008 — Migração da pasta de árvores precisa tratar arquivos não SQLite

**Severidade:** Média/Alta  
**Área:** `src/storage/backup.rs`, migração de `trees/`

Foi identificado um possível descompasso entre o inventário de backup, que considera bancos SQLite, e a movimentação de entradas da pasta legada `trees/`. A migração precisa definir o que fazer com arquivos que não sejam bancos SQLite nessa pasta.

**Impacto**
- Arquivos auxiliares podem ser movidos sem terem sido incluídos na verificação/backup esperada.
- A migração pode tratar diretórios ou arquivos inesperados de forma inadequada.
- Dados não SQLite podem ficar fora da estratégia de recuperação.

**Ação recomendada**
- Inventariar todas as entradas antes de mover qualquer arquivo.
- Classificar bancos SQLite, arquivos auxiliares, diretórios e arquivos desconhecidos.
- Definir política explícita para cada categoria.
- Não mover conteúdo desconhecido sem backup e registro.
- Testar a migração com arquivos mistos e interrupção no meio do processo.

### GFA-009 — O estado de validação do backup/migração ainda não está comprovado pela CI

**Severidade:** Alta  
**Área:** `src/storage/backup.rs`, testes e CI

A implementação recente contém mecanismos de backup, verificação de integridade e testes, mas a execução de CI de referência parou antes das etapas de compilação e testes por causa da formatação.

**Impacto**
- Não há confirmação dessa execução de que os testes de backup/migração passaram.
- A presença de testes no código não equivale à comprovação de que foram executados com sucesso.

**Ação recomendada**
- Corrigir primeiro a formatação e executar a suíte.
- Adicionar testes de falha de backup, banco corrompido, falta de espaço, interrupção e conteúdo inesperado.
- Verificar que o banco original permanece intacto em todos os cenários de falha.

## 3. Achados adicionais de arquitetura e manutenção

### GFA-010 — Scheduler existe, mas a cobertura de handlers é pequena

**Severidade:** Média  
**Área:** `src/core/scheduler.rs`

O scheduler persistente está implementado, mas a inicialização observada registra apenas um handler de execução. A infraestrutura de fila não deve ser confundida com um sistema completo de execução de todos os tipos de tarefa planejados.

**Ação recomendada**
- Documentar quais tipos de tarefa são aceitos e quais handlers estão registrados.
- Definir ciclo de vida, retry, cancelamento, timeout e recuperação após reinício.
- Adicionar handlers somente quando houver contrato e testes específicos.

### GFA-011 — Indexação de símbolos é lexical e limitada

**Severidade:** Média  
**Área:** `src/symbols.rs`

O índice atual reconhece padrões textuais de declarações Rust. Ele não equivale a uma análise semântica completa da linguagem nem a uma resolução de símbolos baseada em compilador.

**Impacto**
- Macros, expansões, declarações complexas, módulos condicionais e construções incomuns podem não ser representados corretamente.
- Resultados podem estar incompletos ou conter falsos positivos.

**Ação recomendada**
- Documentar explicitamente o escopo lexical atual.
- Registrar linguagem, arquivo, posição e confiança/origem de cada símbolo.
- Considerar integração futura com `rust-analyzer` ou infraestrutura baseada em AST quando necessário.

### GFA-012 — Recuperação da memória histórica é lexical, não semântica

**Severidade:** Média  
**Área:** `src/history_memory.rs`, recuperação contextual

A recuperação histórica atual utiliza correspondência lexical/termos. Isso é útil e leve, mas não deve ser descrito como busca semântica ou compreensão completa do histórico.

**Impacto**
- Perguntas com vocabulário diferente do registro original podem não recuperar a informação correta.
- Termos comuns podem trazer resultados pouco relevantes.
- A ausência de resultado lexical não significa que a memória não exista.

**Ação recomendada**
- Preservar a busca lexical como uma estratégia.
- Registrar origem, data, projeto e relevância dos resultados.
- Avaliar busca híbrida (lexical + embeddings ou reranking) como evolução, sem substituir a memória relacional.
- Testar relevância e isolamento entre projetos.

### GFA-013 — Sentinela observa operações mediadas, não todo o estado do sistema

**Severidade:** Média  
**Área:** `src/sentinel.rs`, integração com ferramentas

A Sentinela observada está ligada às operações que passam pelos pontos de integração instrumentados. Ela não deve ser considerada um monitor universal de alterações no filesystem ou de ações realizadas fora do Grifo.

**Impacto**
- Mudanças externas feitas por editor, terminal ou outro processo podem não gerar evidência na Sentinela.
- A ausência de evento não prova que nenhum arquivo foi alterado.

**Ação recomendada**
- Documentar os limites de observação.
- Distinguir eventos observados, eventos inferidos e estado não verificado.
- Avaliar monitoramento externo de filesystem quando houver necessidade real.

### GFA-014 — Arquivos de documentação estão divergentes do código atual

**Severidade:** Média  
**Área:** documentação

A leitura encontrou documentos com diferentes níveis de atualização. Exemplos:
- `ARCHITECTURE.md` descreve uma visão mais antiga da arquitetura.
- `SQLITE-ARCHITECTURE.md` não acompanha claramente todos os bancos e responsabilidades atuais.
- `PROVIDER-MODEL-CATALOG.md` e documentos de provedores não refletem integralmente o caminho real do runner.
- `IMPLEMENTATION_STATUS.md` não acompanha toda a evolução recente do Context Builder e da infraestrutura de armazenamento.
- `ROADMAP.md` contém itens cujo estado não está claramente sincronizado com a implementação já presente.

**Impacto**
- Desenvolvedores e modelos podem tomar decisões com base em uma arquitetura que já mudou.
- Funcionalidades planejadas podem ser confundidas com funcionalidades implementadas.
- A documentação pode induzir duplicação de módulos ou integração incorreta.

**Ação recomendada**
- Manter documentos de arquitetura, status e roadmap com responsabilidades distintas.
- Identificar claramente: implementado, parcial, planejado, experimental e não validado.
- Atualizar o mapa de código e os contratos de API após alterações relevantes.

### GFA-015 — Banco SQLite versionado no repositório

**Severidade:** Alta para higiene e privacidade do repositório  
**Área:** raiz do repositório / Git

Foi encontrado o arquivo `grifo.sqlite3` rastreado pelo Git. O `.gitignore` atual contém regras para arquivos SQLite, mas isso não remove automaticamente um arquivo que já esteja versionado.

**Impacto**
- Dados locais ou históricos podem ser publicados acidentalmente.
- O arquivo pode ficar desatualizado em relação ao schema.
- Commits podem carregar estado mutável que deveria ser criado localmente.

**Ação recomendada**
1. Inspecionar o conteúdo e confirmar se há dados pessoais, segredos ou histórico privado.
2. Se for apenas banco de exemplo, substituir por fixture sintética e documentada.
3. Se não for necessário, removê-lo do controle de versão em commit específico.
4. Manter apenas schema, migrações e dados de teste não sensíveis.

**Importante:** não apagar ou substituir esse banco antes de confirmar sua finalidade e preservar o que for necessário.

### GFA-016 — Executável `grifo-git` versionado sem documentação suficiente

**Severidade:** Média  
**Área:** raiz do repositório / distribuição

Foi encontrado um arquivo executável `grifo-git` versionado, com aproximadamente 614 KB, cuja finalidade, origem, arquitetura-alvo e processo de reprodução não estão suficientemente claros na documentação examinada.

**Impacto**
- O binário pode não funcionar em outras distribuições/arquiteturas.
- Não há garantia clara de reprodutibilidade.
- Atualizações podem ser feitas sem o código-fonte ou instruções correspondentes.

**Ação recomendada**
- Identificar a origem e o código-fonte que o gera.
- Documentar plataforma, arquitetura e dependências.
- Preferir pipeline de build/release reproduzível ou distribuição separada.
- Não remover até entender sua função.

### GFA-017 — Orquestração entre provedores ainda não equivale a colaboração autônoma entre especialistas

**Severidade:** Média/Alta — depende do objetivo de produto  
**Área:** `src/orchestration.rs`, provedores, runner e documentação

O repositório possui cadastro/seleção de provedores e estruturas relacionadas à orquestração. Isso não demonstra, por si só, um ciclo completo de colaboração entre modelos com papéis especializados, revisão independente, resolução de divergências e aprovação de resultados.

**Impacto**
- A existência de vários provedores pode ser confundida com um sistema multiagente completo.
- Não há garantia de que um segundo modelo seja convocado automaticamente para revisar o trabalho do primeiro.
- Papéis como Analista, Implementador e QA ainda precisam de contratos, ferramentas, memória e critérios de conclusão próprios.

**Ação recomendada**
- Documentar o que a orquestração atual realmente executa.
- Definir contratos explícitos para cada papel especializado.
- Separar seleção/fallback de provedor de colaboração entre especialistas.
- Exigir evidências e validações antes de considerar uma tarefa concluída.

## 4. Limites da auditoria

Os itens seguintes não foram validados integralmente nesta leitura:

1. Execução completa do Grifo em ambiente Linux real.
2. Compilação e suíte de testes do commit de referência — a CI parou na formatação.
3. Integração real com cada provedor e modelo.
4. Conteúdo interno do banco `grifo.sqlite3`.
5. Funcionamento e origem do binário `grifo-git`.
6. Comportamento da interface em navegador com sessão e dados reais.
7. Migração de dados reais de instalações anteriores.
8. Operações externas ao Grifo que não passam pelas ferramentas instrumentadas.

Esses pontos devem ser tratados como pendências de validação, não como falhas comprovadas.

## 5. Ordem sugerida para tratar os achados

| Ordem | Itens | Motivo |
|---|---|---|
| 1 | GFA-001, GFA-002 | Recuperar validação e proteger conhecimento já salvo |
| 2 | GFA-003, GFA-004 | Impedir mistura de contexto entre projetos e tarefas |
| 3 | GFA-005, GFA-006 | Corrigir compatibilidade e segurança de provedores |
| 4 | GFA-007, GFA-008, GFA-009 | Garantir preservação e recuperação dos bancos |
| 5 | GFA-015, GFA-016 | Revisar conteúdo e artefatos versionados |
| 6 | GFA-010 a GFA-014, GFA-017 | Evoluir capacidades e alinhar documentação |

A ordem é uma recomendação técnica, não uma autorização para executar as alterações. Cada correção deve ser planejada e validada separadamente.

## 6. Registro de alterações deste documento

- **2026-12-08:** primeira auditoria estática do commit `05f6b1c78d0836066a3cc443e74a84980c3e78e4`.
- Nenhum código-fonte, banco de dados ou configuração funcional foi alterado nesta etapa.
- Este documento deve ser atualizado conforme os achados forem reproduzidos, corrigidos e testados.

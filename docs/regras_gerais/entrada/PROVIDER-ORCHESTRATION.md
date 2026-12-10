# Orquestração multi-provedor — plano técnico

## Objetivo

Permitir que o Grifo utilize provedores de API próprios, agregadores e modelos locais, priorizando opções gratuitas e mantendo suporte futuro a serviços pagos. A troca de provedor não pode apagar o contexto, a memória, as ferramentas ou o estado da tarefa.

## Estado atual verificado

- `AgentConfig` guarda apenas um provedor, uma URL, uma chave e um modelo.
- `config.rs` reconhece Llamafile, Ollama, OpenAI, Anthropic, DeepSeek, NVIDIA NIM e endpoint remoto compatível com OpenAI.
- `intelligence/single.rs` constrói um único `ModelConfig` por conversa e mantém a execução de ferramentas no backend.
- `intelligence/llm.rs` faz uma chamada simples sem streaming, separada do runner.
- `/api/test` consulta `/models`, mas não mantém catálogo, cotas, saúde ou histórico de falhas por provedor.
- A documentação existente declara que nenhum provedor foi testado com servidor real.

## Arquitetura alvo

1. **Provider Registry** — cadastro de conexões/provedores, tipo (local, direto ou agregador), endpoint, credencial referenciada, estado habilitado e metadados.
2. **Model Catalog** — modelos associados a uma conexão, capacidades verificadas, contexto máximo conhecido, suporte a streaming/tool calling, custo e política de disponibilidade. Metadados desconhecidos permanecem desconhecidos; não presumir capacidades.
3. **Provider Adapters** — adaptadores por protocolo. OpenAI-compatible é uma família de adaptadores, não uma garantia de equivalência total. Anthropic nativo e APIs específicas podem ter adaptadores próprios.
4. **Task Router** — seleciona candidatos conforme tarefa, capacidades necessárias, política gratuita-primeiro, preferência do usuário e estado de saúde/cota.
5. **Execution Session** — mantém histórico/contexto e estado da tarefa independente do modelo selecionado. Troca de modelo deve reconstruir o contexto necessário sem duplicar efeitos de ferramentas.
6. **Usage & Health Ledger** — registra provedor/modelo, latência, tokens reportados, custo conhecido, falhas, rate limits, reset de cota quando informado e última verificação.
7. **Secrets Store** — credenciais fora de prompts, logs, respostas ao navegador e tabelas de histórico. Começar com armazenamento local protegido; avaliar integração com keyring do sistema depois.

## Política inicial de seleção

- Prioridade: gratuito primeiro; pago permitido somente quando explicitamente habilitado pelo usuário.
- Gratuito não significa custo zero garantido: registrar plano, limites e origem da informação; não inferir que um endpoint é gratuito.
- Respeitar limites configurados pelo usuário e dados de cota reportados pelo provedor.
- Não selecionar modelos que não atendam aos requisitos da tarefa.
- Em empate, considerar saúde, latência recente e preferência do usuário.
- Não enviar dados sensíveis a serviços externos sem escolha/configuração explícita.
- Fallback automático somente para falhas transitórias ou limites; erros de autenticação/configuração não devem causar ciclos de repetição.
- Nunca repetir automaticamente uma chamada que já executou ferramentas ou efeitos colaterais sem uma garantia de idempotência.

## Contrato de capacidade

Cada modelo deve declarar capacidades como dados verificáveis: chat, streaming, tool calling nativo, contexto, saída máxima, visão e JSON estruturado. Valores podem ser `supported`, `unsupported` ou `unknown`. O runner atual usa chamadas de ferramenta em texto JSON; esse modo deve continuar como fallback independente de tool calling nativo.

## Persistência proposta

Começar no SQLite existente, com migrações versionadas e tabelas separadas:
- `provider_connections`: identidade e configuração não secreta da conexão.
- `provider_secrets`: não armazenar texto puro nesta tabela; guardar apenas referência ao mecanismo de segredo.
- `provider_models`: modelos e capacidades.
- `provider_usage`: consumo e custos observados.
- `provider_health`: disponibilidade, erros e timestamps.
- `routing_policies`: política global e preferências por tarefa.

Chaves primárias estáveis; exclusão/desativação de conexão não apaga histórico de uso. Não criar um segundo SQLite sem justificativa concreta.

## Etapas de entrega

### Fase 1 — Fundação
- Documentar contratos, política e migração.
- Introduzir tipos internos para conexão, modelo, capacidade, política e classificação de falhas.
- Preservar compatibilidade com `grifo-config.json` legado.
- Testes unitários puros para classificação e ordenação de candidatos.

### Fase 2 — Conectores
- Adaptador OpenAI-compatible genérico.
- Adaptadores específicos quando necessário (começar pelos serviços escolhidos).
- Testes HTTP simulados para autenticação, modelos, streaming, respostas e erros.
- Não exigir chaves reais nos testes CI.

### Fase 3 — Cadastro e painel
- CRUD de conexões, teste de conexão e descoberta de modelos.
- Segredos protegidos, sem devolvê-los ao navegador.
- Habilitar/desabilitar modelos e marcar gratuito/pago com origem da informação.

### Fase 4 — Roteador e fallback
- Perfis de tarefa (chat, planejamento, análise, implementação, revisão).
- Ranking determinístico e explicável.
- Fallback seguro com classificação de erros e prevenção de repetição de efeitos.

### Fase 5 — Métricas e maturidade
- Histórico de uso, limites e saúde.
- Alertas de cota, custos e indisponibilidade.
- Testes de integração com provedores reais opcionais, nunca obrigatórios no CI.

## Critérios de aceite

- Configurações antigas continuam carregando sem perda.
- Mais de uma conexão pode ficar cadastrada simultaneamente.
- Chaves não aparecem em logs, prompts, API pública ou histórico.
- O roteador explica a escolha e os motivos de exclusão dos candidatos.
- Provedores gratuitos são preferidos quando atendem à tarefa.
- Serviços pagos só entram conforme política explícita.
- Limite, indisponibilidade e falha de autenticação são diferenciados.
- Uma troca de modelo preserva o estado da conversa/tarefa.
- Uma ferramenta com efeito colateral não é repetida automaticamente por fallback.
- CI cobre lógica e HTTP simulado; testes com chaves reais são manuais e opcionais.

## Fora do primeiro corte

- Agentes especialistas autônomos.
- Compra automática de créditos ou ativação de planos.
- Inferir preços/quotas sem fonte confiável.
- Distribuir a memória entre vários bancos.
- Prometer compatibilidade universal de tool calling entre provedores.


## Primeira implementação do cadastro

A API local agora expõe:
- GET /api/providers — lista conexões sem devolver credenciais.
- POST /api/providers — cria ou atualiza uma conexão; ao atualizar, enviar id.
- DELETE /api/providers/{id} — remove conexão e sua credencial associada.

Campos: name, provider (identificador livre com letras/números/hífen/underscore), kind (direct/aggregator/local), base_url, model, access_tier (free/paid/unknown), enabled, priority e api_key.

O cadastro fica em provider_connections dentro de grifo.sqlite3. O banco armazena apenas secret_ref; as chaves ficam em grifo-secrets.json, separado do banco, protegido com permissão 0600 em sistemas Unix, substituição por arquivo temporário e exclusão do Git. A API devolve apenas api_key_set. Enviar api_key vazio numa atualização mantém a credencial existente.

A conexão cadastrada ainda não é usada pelo runner. O cadastro é infraestrutura administrativa; a seleção/execução multi-provedor virá após adaptadores e testes. O endpoint também não verifica cotas nem confirma se o plano é gratuito: access_tier é uma declaração de configuração do usuário, não uma descoberta automática.


## Seleção global — primeira camada implementada (07/12/2026)

O painel do Modo Grifo oferece uma IA principal e alternativas opcionais. A seleção fica em orchestration_settings no SQLite e é servida por GET/PUT /api/orchestration. O chat principal respeita a IA principal explicitamente escolhida. Uma seleção paga explícita pode ser usada; custo desconhecido continua inelegível. Se a principal falhar ou estiver desabilitada, o chat informa o erro e não muda silenciosamente de modelo.

As alternativas são apenas cadastradas nesta etapa. Não são iniciadas, não são chamadas em segundo plano e não são executadas em paralelo. A convocação por tarefa, a colaboração simultânea e o uso do seletor por todos os módulos permanecem pendentes. Ver também ../docs/ORQUESTRADOR-LEVE.md.

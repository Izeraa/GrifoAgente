# Grifo Agent 🦅

> Um agente local em Rust: interface web, modelo de IA de sua escolha, ferramentas restritas a uma pasta autorizada e memória em SQLite.

**Versão em evolução de 07/12/2026.** Esta documentação descreve o que o código contém. O que foi *testado* e o que *não* foi está em [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md). O CI do GitHub Actions executa `cargo fmt --all -- --check`, `cargo check --locked` e `cargo test --locked`. Confira o resultado da execução correspondente ao commit que você está usando; CI verde não substitui testes de integração e validação real.

> **Grifo Agent — não é um agente de IA. É o agente que permite que qualquer IA seja um agente.** 🤣
>
> **Inteligência não é fazer mais. É fazer melhor.**
>
> **Não precisa ser a IA mais inteligente. Precisa ser eficaz.**
>
> O Grifo trabalha para que qualquer IA consiga produzir mais com os recursos que possui.

**O Grifo não precisa ser o melhor. Precisa ser eficiente. E eficiência também é uma forma de poder.**

*Gaste menos tokens, eu prometo — essa mensagem pode ser um clickbait. 🤣🤣🤣* **O objetivo não é ser o agente mais pesado ou o modelo mais famoso: é ser eficiente, inclusive em computadores com pouca memória.**

## O que existe

- Backend Rust 2021 (Tokio + Axum), servindo a interface web em `127.0.0.1:3000`.
- Duas interfaces de chat: **Modo Grifo** e **Modo Yoagent**, ambas com seletor entre **Orientado pelo Grifo** e **Liberdade da IA**. No modo livre, o modelo decide a abordagem e pode usar as ferramentas habilitadas; no Modo Grifo, o modo livre respeita as opções de ferramentas e escrita configuradas. Veja [docs/MODOS-DE-TRABALHO-IA-EXTERNA.md](docs/MODOS-DE-TRABALHO-IA-EXTERNA.md).
- **Roteamento multi-provedor em runtime**: o chat prioriza conexões locais e conexões remotas explicitamente marcadas como gratuitas; custos desconhecidos e pagos ficam fora da seleção automática. Sem conexão elegível, mantém a configuração legada. Ver [docs/ROTEAMENTO-PROVEDORES.md](docs/ROTEAMENTO-PROVEDORES.md).
- **Orquestrador leve**: IA principal e alternativas opcionais, com catálogo de modelos consultado manualmente por conexão. A descoberta lê apenas `/models`, não inicia modelos, não envia prompts e mantém capacidades/preços desconhecidos até confirmação. Ver [docs/ORQUESTRADOR-LEVE.md](docs/ORQUESTRADOR-LEVE.md).
- **Fonte do modelo** configurável: Llamafile, Ollama, ChatGPT/OpenAI, Claude (Anthropic), DeepSeek, NVIDIA NIM e outro endpoint compatível com OpenAI. Ver [docs/PROVIDERS.md](docs/PROVIDERS.md).
- **Gerenciador de Projetos 🗂️**: cadastra uma pasta dentro da pasta autorizada, lê arquivos textuais com limites, armazena conteúdo e metadados em `projects.sqlite3`, indexa declarações comuns em várias linguagens e oferece navegação por colunas e envio de um arquivo selecionado à IA. Não reorganiza arquivos nem substitui a Árvore. Ver [docs/PROJETOS-E-LEITURA.md](docs/PROJETOS-E-LEITURA.md).
- **Árvore do projeto** (módulo Tree): editor visual, um `.sqlite` por subprojeto, numeração § (Indice1–5), funções por arquivo, estado e % de conclusão, importação/exportação de estrutura `.txt`, análise de funções pela IA e o `SendSqlite` (prompt de contexto). As setas registram relações direcionais e a relação mútua `coexiste com`, com índices de entrada e saída no SQLite. Ver [docs/SQLITE-ARCHITECTURE.md](docs/SQLITE-ARCHITECTURE.md).
- Edição de arquivo por IA no Yoagent: `/editar` + `/aplicar` (com confirmação e `.bak`).
- Ferramentas de workspace no runner: `read_range` recupera somente as linhas necessárias; `patch_file` aplica um trecho literal único com SHA-256 obrigatório, backup e revalidação. A escrita continua condicionada à opção de escrita. Consulte [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md) para separar código presente de validação executada.
- **Grifo Sentinela**: diário SQLite das missões e botão na interface para ligar/desligar o observador e o runtime local. A arquitetura de continuidade entre agentes está em [docs/SENTINELA-CONTINUIDADE.md](docs/SENTINELA-CONTINUIDADE.md). O módulo Rust `llama_runtime` gerencia o executável `llama-server` do llama.cpp, procurando um modelo `.gguf` na pasta `guf/` da raiz do projeto. O modelo não é baixado nem versionado; instale o llama.cpp e deixe `llama-server` no PATH. A primeira versão usa `127.0.0.1:8080`, contexto 2048 e escolhe automaticamente um GGUF da pasta. Se o servidor já estiver ativo externamente, o Grifo pode utilizá-lo, mas não o encerra ao desligar. Propostas continuam pendentes de revisão humana. API: `/api/sentinel/settings`, `/api/sentinel/runtime`, `/api/sentinel/missions`, `/api/sentinel/missions/{id}/events`, `/api/sentinel/missions/{id}/analyze` e `/api/sentinel/proposals`.
- Histórico de conversa em SQLite (últimas 60 mensagens).

## Conhecimento relacional: árvores, genealogia e grafos

No Grifo, árvore genealógica e grafo não são ideias opostas ou sistemas separados. **Uma árvore é uma forma particular de grafo**, organizada hierarquicamente. A árvore mostra a estrutura e a origem das relações; o grafo amplia essa visão, permitindo observar conexões entre elementos de diferentes ramos e níveis.

Essa relação é importante para a arquitetura do conhecimento: cada informação pode ter uma posição na estrutura e, ao mesmo tempo, manter ligações com outras informações, arquivos, funções, conceitos e partes do projeto. Assim, o conhecimento não fica limitado a uma lista de pastas ou a uma hierarquia isolada.

A própria interface das árvores utiliza controles de **entrada e saída**, identificados visualmente pelos botões verde e vermelho, para mostrar as relações do elemento com o restante da estrutura. Eles tornam visível o fluxo das conexões: de onde uma relação chega e para onde ela segue.

A interface agora permite alternar entre a disposição hierárquica e uma visão de grafo, que reorganiza temporariamente os mesmos nós pelas conexões existentes. Também permite destacar as relações de entrada e saída de um item. A disposição anterior pode ser restaurada ao voltar para a árvore. A proposta é tratar a árvore como uma representação navegável do conhecimento e o grafo como a visão das relações que atravessam essa estrutura. As duas perspectivas trabalham juntas, conectadas à memória SQLite e ao contexto utilizado pelos modelos de IA. A relação especial **coexiste com** é simétrica e representa elementos que existem ou atuam em conjunto, sem afirmar que um depende do outro. Cada elemento mantém até cinco posições de índice/subíndice, e as relações são consultáveis pelos sentidos de entrada e saída.

> **Princípio do Grifo:** uma IA não deve apenas armazenar informações. Deve preservar e explorar a origem, as relações, as dependências e a evolução de cada conhecimento.

## IA externa e continuidade

Use `/tarefa <objetivo>` para criar e despachar uma tarefa, `/tarefas` para listar, `/continuar <id>` para entregar o contexto de uma tarefa anterior a qualquer modelo selecionado, `/handoff <id>` para salvar uma versão imutável, `/handoffs <id>` para listar versões e `/status-tarefa <id> | <estado> | [observação]` para registrar uma transição. A API oferece contexto, artefatos, histórico e handoffs versionados em `/api/work-tasks`. Com o Sentinela ativo e ferramentas habilitadas, o Grifo registra arquivos alterados e hashes antes/depois, associa missões à tarefa e revalida os hashes conhecidos antes de uma retomada. Divergências são apresentadas à IA como alertas; não são sobrescritas automaticamente. Uma sessão concluída deixa a tarefa em `partial` até revisão humana. O Context Builder atual combina objetivo, estado, histórico, missões e artefatos; integração dinâmica com Árvore, Git e índice de símbolos continua em evolução.

O Grifo fornece ferramentas, permissões, contexto e memória para que modelos locais ou externos trabalhem nos arquivos como agentes. **Não é um agente de IA no sentido de ser um modelo autônomo: é o agente coordenador que permite que qualquer IA atue como agente.** O modelo escolhido mantém liberdade de raciocínio; o Grifo controla as operações no computador. A Task Intelligence já mantém tarefas, contexto de continuidade e handoffs versionados. A recuperação automática de conhecimento a partir de toda a Árvore, Git e índice de símbolos ainda é uma etapa futura.

## O que ainda NÃO existe

O orquestrador adaptativo completo, a memória com proveniência detalhada e resolução persistente de divergências, Handoff, Mascarados e Professores como módulos especializados, integração MCP e o scheduler completo continuam em evolução. A persistência inicial de tarefas já está implementada; dependências, cancelamento e deduplicação ainda estão pendentes. A visão de longo prazo inclui uma API local segura acessível pelo celular, integração com VS Code/VSCodium, tradução assistida de Rust para Kotlin e um editor próprio mais poderoso. Essas ideias ficam registradas para o futuro distante: não desviam as etapas atuais de fazer os modelos funcionarem e consolidar o núcleo.

## Requisitos e execução (Linux / Kubuntu)

- Rust e Cargo; um servidor de modelo acessível (Llamafile, Ollama ou API remota) e uma pasta de projeto para autorizar.
- Na raiz: `chmod +x run.sh && ./run.sh` — menu: 1 iniciar, 2 fechar, 3 `cargo build`, 4 `cargo run`. (`./run.sh 1` inicia direto.)
- Abra `http://127.0.0.1:3000`.

| Página | Endereço |
|---|---|
| Portal | `/` |
| Modo Grifo | `/grifo/grifo.html` |
| Árvore | `/grifo/arvore.html` |
| Gerenciador de Projetos | `/grifo/projetos.html` |
| Modo Yoagent | `/yoagent/yoagent.html` |

## Configuração

Em **Configurações** (ícone de engrenagem): escolha a fonte do modelo, o endereço, a API Key e o modelo quando a fonte exigir, e a pasta autorizada. Existe um modelo em `grifo-config.example.json`. Os arquivos reais `grifo-config.json` e `grifo-secrets.json` **não devem ser versionados**.

## Segurança

- O servidor escuta só em `127.0.0.1`. **Não há autenticação nas rotas `/api/*`**: não exponha em rede nem troque para `0.0.0.0` sem implementar autenticação, autorização, CORS e limites.
- Ferramentas e rotas de arquivo ficam dentro da pasta autorizada (caminho canonicalizado, bloqueio de `../` e de links simbólicos externos).
- Escrita: `/api/fs/write` só sobrescreve arquivo existente, exige a opção de escrita ligada e cria `<arquivo>.bak`.
- Credenciais ficam em `GrifoAgente/grifo-secrets.json`, separadas da configuração e do banco principal, com permissão 600 em Linux; não são devolvidas ao navegador.
- Dados locais ignorados pelo Git: ver `.gitignore`.

## Limites

Resumo em [docs/GRIFO-LIMITES.md](docs/GRIFO-LIMITES.md). O PC alvo é modesto (Celeron N4020, 4 GB de RAM): não aumente limites sem testar.

## Identidade visual

O avatar oficial do Grifo Client é o Grifo cientista: óculos de cientista, jaleco branco e camisa preta por baixo. Consulte [docs/IDENTIDADE-VISUAL-GRIFO.md](docs/IDENTIDADE-VISUAL-GRIFO.md) para a especificação e o estado do asset visual.

## Documentação

**Para continuidade por outras IAs:** comece por [AI-HANDOFF.md](AI-HANDOFF.md), que aponta para o [mapa do código](docs/AI-CODE-MAP.md), o [modelo de dados SQLite](docs/AI-DATA-MODEL.md) e a [referência da API](docs/AI-API-REFERENCE.md).

- [Filosofia do Grifo](docs/FILOSOFIA.md)
- [Orquestrador leve — IA principal e alternativas](docs/ORQUESTRADOR-LEVE.md) — uma IA basta; alternativas não iniciam nem consomem recursos só por estarem cadastradas.
- [Orquestração, memória e democratização](docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md) — decisões acordadas, contratos propostos e etapas ainda planejadas.
- [Plano de evolução](docs/PLANO-EVOLUCAO.md) · [Roadmap](ROADMAP.md) · [Status de implementação](IMPLEMENTATION_STATUS.md)
- [Arquitetura modular](docs/ARQUITETURA-MODULAR.md) · [Executor de tarefas](docs/EXECUTOR-TAREFAS.md) · [Dados locais](docs/DADOS-LOCAIS.md)
- [SQLite](docs/SQLITE-ARCHITECTURE.md) · [Provedores](docs/PROVIDERS.md) · [Roteamento](docs/ROTEAMENTO-PROVEDORES.md) · [Limites](docs/GRIFO-LIMITES.md)
- [Mapa do código](docs/AI-CODE-MAP.md) · [Modelo de dados](docs/AI-DATA-MODEL.md) · [Referência da API](docs/AI-API-REFERENCE.md)
- [CHANGELOG](CHANGELOG.md) · [ARCHITECTURE](ARCHITECTURE.md) · [VSCODE-INTEGRATION](docs/VSCODE-INTEGRATION.md) · [Projetos e leitura](docs/PROJETOS-E-LEITURA.md)

## Mascarados 🎭 e Professores 👨‍🏫 (planejado)

Mascarados são personas de prompt sobre a IA do Grifo (Analista de Sistemas, Implementador, Revisor/QA): simples e econômicos, mas não especialistas estruturais. Professores são os mesmos papéis como módulos de software reais, com ferramentas e processos próprios e resultados verificáveis. Nenhum dos dois está implementado. Regra: nenhum módulo declara sucesso só porque o modelo disse que terminou; é preciso evidência (diff, compilação, teste, relatório).

## Filosofia e arquitetura evolutiva

O lema é: **Inteligência não é fazer mais. É fazer melhor.** O Grifo combina ferramentas locais/offline, ferramentas online, bibliotecas e modelos conforme a tarefa e os recursos da pessoa. A missão inclui democratizar a capacidade de criar e preservar a intenção de quem constrói o projeto. Consulte [docs/FILOSOFIA.md](docs/FILOSOFIA.md) e [docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md](docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md).

### Memória Git no SQLite

O Grifo pode indexar até 100 commits recentes em `grifo.sqlite3` com `git_sync_history` ou `POST /api/git/sync`. O índice relaciona repositório, branch/HEAD, commit, autor, data, assunto e caminhos dos arquivos alterados, sem duplicar o conteúdo versionado. `git_history_search` e `GET /api/git/history?q=...` pesquisam assunto, autor e caminho de arquivo. A sincronização é incremental por upsert: commits já conhecidos são atualizados sem duplicação. A pesquisa só consulta o que já foi sincronizado; execute a sincronização após novos commits para atualizar o índice.

### Diff Git ligado a símbolos Rust

A ferramenta git_changed_symbols e a rota GET /api/symbols/changed?path=... comparam as linhas novas/modificadas de HEAD^..HEAD com os intervalos de declarações no índice Rust atual. Isso destaca funções e tipos cujo corpo/declaração cruza as linhas alteradas. Execute symbol_index depois de atualizar o código para o HEAD. A análise cobre somente o último commit, não lista símbolos removidos e não prova dependências semânticas; combine com symbol_impact para investigar chamadores.

### Índice de símbolos e impacto de chamadas Rust

O módulo `symbols.rs` indexa declarações Rust (`fn`, `struct`, `enum`, `trait`, `mod`, `type`, `const`, `static`) e referências lexicais a chamadas em `grifo.sqlite3`. O runner oferece `symbol_index` e `symbol_impact`; a API oferece `POST /api/symbols/index` e `GET /api/symbols/impact?path=...`. Reindexe após alterações. O analisador não compila nem executa código e não é um parser semântico completo: chamadas são associadas por nome, podendo haver ambiguidades entre métodos, módulos e funções homônimas. Confirme os locais antes de alterar dependências.

### Mapa de impacto Git + Árvore

A ferramenta `git_tree_impact` e a rota `GET /api/git/impact?q=...&limit=...` cruzam os caminhos dos commits já indexados com os caminhos dos nós nas árvores SQLite. Quando encontra correspondência exata dentro da pasta autorizada, retorna as funções cadastradas e as relações de entrada/saída daquele nó. A análise é somente leitura, limitada a 30 commits e 80 correspondências por consulta. Arquivos sem nó correspondente são listados separadamente. **Não infere dependências nem afirma que uma função foi alterada**: mostra relações já cadastradas para orientar a revisão. Sincronize Git e mantenha a Árvore atualizada antes de consultar.

### Integração com Git

O backend e o runner oferecem `git_inspect` e as rotas `/api/git/{status,diff,diff_full,diff_staged,log,branches}`, `POST /api/git/sync`, `GET /api/git/history`. A integração usa o executável Git instalado no sistema, sem dependência Rust adicional, e é estritamente somente leitura. Por segurança, a raiz do repositório precisa ser exatamente a pasta autorizada; repositórios pais ou externos são recusados. Nenhum comando arbitrário é aceito, e não há `add`, `commit`, `reset`, `clean`, `pull` ou `push` automático. Checkpoints/commits controlados com aprovação explícita ficam para uma etapa posterior.

### Operações de edição localizada

O backend oferece `GET /api/fs/read-range` para recuperar intervalos de linhas e `POST /api/fs/patch` para substituir um trecho exato e único de um arquivo existente. O patch exige `write: true`, respeita a pasta autorizada, verifica que o trecho aparece exatamente uma vez, cria backup com sufixo temporal e preserva as permissões do arquivo. Se o trecho não aparecer exatamente uma vez, a operação é recusada. Essas rotas são uma base de execução localizada; busca semântica de símbolos, indexação incremental e orquestração de QA continuam no roadmap.

A arquitetura admite SQLite por módulo ou bancos compartilhados. A escolha deve ser guiada por isolamento, consistência, custo de manutenção e necessidade de consultas cruzadas — não por uma regra de que tudo precisa caber em um único arquivo.

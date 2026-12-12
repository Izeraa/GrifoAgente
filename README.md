# Grifo Agent 🦅
## não é um agente de IA, É o agente que permite que qualquer IA seja um agente.🤣.
## Informações Tecnicas : 
> Um agente local em Rust: interface web, modelo de IA de sua escolha, ferramentas restritas a uma pasta autorizada e memória em SQLite.
> Um agente local desenvolvido em Rust, com interface web, memória SQLite, ferramentas controladas e suporte a modelos de IA locais ou externos.

O Grifo conecta uma IA a um ambiente de trabalho autorizado. Ele fornece contexto, memória e ferramentas para que o modelo escolhido consiga trabalhar com arquivos, projetos e código.

O raciocínio continua sendo responsabilidade da IA. 
O Grifo organiza o ambiente, controla as operações disponíveis e preserva o conhecimento produzido durante o trabalho.

## Filosofia

> **Grifo Agent — não é um agente de IA. É o agente que permite que qualquer IA seja um agente.** 🤣

> **O Grifo não precisa ser o melhor. Precisa ser eficiente. E eficiência também é uma forma de poder.**

> **Inteligência não é fazer mais. É fazer melhor.**

> **Não precisa ser a IA mais inteligente. Precisa ser eficaz.**

> **O Grifo não pretende competir para descobrir qual modelo é o mais inteligente. Seu objetivo é permitir que diferentes modelos aproveitem melhor os recursos disponíveis.**

> **Uma IA local, uma API gratuita ou um modelo pago podem trabalhar no mesmo ambiente, utilizando as ferramentas e o conhecimento que o Grifo disponibiliza.**

> **Gaste menos tokens, eu prometo — essa mensagem pode ser um clickbait. 🤣🤣🤣**

> **O objetivo não é construir o agente mais pesado ou depender do modelo mais famoso. É desenvolver uma estrutura eficiente, inclusive para computadores com pouca memória.**

> **O Grifo trabalha para que qualquer IA consiga produzir mais com os recursos que possui**.


## Princípios fundamentais

- **Liberdade de escolha:** o usuário escolhe o modelo e o provedor de IA.
- **Autoridade do usuário:** permissões, custos e decisões importantes permanecem sob controle humano.
- **Eficiência:** o Grifo recupera apenas o contexto necessário, evitando trabalho repetido.
- **Liberdade de raciocínio:** a IA pode escolher como resolver o problema dentro do objetivo e das permissões concedidas.
- **Memória persistente:** informações, relações, decisões e evidências podem sobreviver ao encerramento de uma conversa.
- **Rastreabilidade:** alterações e resultados precisam de evidências, não apenas de declarações do modelo.

## Como o Grifo trabalha

O Grifo não precisa pensar no lugar da IA. Ele precisa preparar o ambiente para que ela possa trabalhar melhor.


O usuário continua sendo a autoridade sobre o projeto.


**O Grifo não precisa ser o melhor. Precisa ser eficiente. E eficiência também é uma forma de poder.**

*Gaste menos tokens, eu prometo — essa mensagem pode ser um clickbait. 🤣🤣🤣* 
***O objetivo não é ser o agente mais pesado ou o modelo mais famoso: é ser eficiente, inclusive em computadores com pouca memória.**

## Critério Permanente : 
    - [§1.0]  O Grifo fornece contexto e ferramentas; a IA fornece raciocínio. O usuário mantém autoridade sobre permissões, custos e decisões. A eficiência reduz trabalho repetido, não a capacidade intelectual do modelo.

## CAMADA 1 : Usabilidade :
- [§1.0] Conecta uma I.A a uma Pasta e seus arquivos 
- [§2,0] Orquestra varias I.A.S a uma Pasta e seus arquivos
- [§3.0] Modos no Chat: 
- [§3.1] Orientado pelo Grifo É o modo de execução econômica e direcionada. 
                O Grifo deve preparar o contexto necessário a partir da memória, da árvore, dos símbolos, do Git e do estado da tarefa.
                Deve entregar um objetivo claro, instruções e critérios de conclusão.
                Deve declarar o que não foi solicitado, evitando revisões gerais e refatorações fora do escopo.
                A IA continua livre para raciocinar e escolher a solução dentro do objetivo e das permissões.
                Verificações necessárias para provar a correção do trabalho continuam permitidas e esperadas.
                A persistência de tarefas, o Context Builder inicial e os snapshots versionados de handoff já existem. O formato canônico independente de modelo e a separação entre estado estruturado e pacote textual do executor ainda precisam ser consolidados.
- [§3.2] Modos no Chat: Liberdade da IA : É o modo de autonomia de abordagem.
                A IA pode explorar, analisar, planejar, decidir a sequência de ferramentas e implementar a solução.
                Não recebe um roteiro obrigatório de indexação ou investigação imposto pelo Grifo.
                Pode executar verificações pertinentes e escolher abordagens diferentes das sugeridas pelo Grifo.
                Não recebe autorização para trabalho fora do pedido só porque está no modo livre.
                Não ganha ferramentas que não estejam habilitadas na interface.
                
- [§3.3] Modos no Chat: **DIF** — a IA envia patches que apontam unidades numeradas do arquivo (com hash); o Grifo aplica de forma mecânica e recusa em caso de dúvida. Ver `docs/verdades/MODOS-DIF-LEGO.md`.
- [§3.4] Modos no Chat: **LEGO** — o arquivo vira blocos em SQLite com ID permanente e posição mutável; a IA consulta só o mapa e um exportador remonta o arquivo fielmente. Ver `docs/verdades/MODOS-DIF-LEGO.md`.
- [§3.5] **Modo Colmeia:** ambiente visual de células de trabalho (cada uma com função, IAs, redes, conexões tipadas e chat próprio). A Colmeia coordena solicitações por célula e acompanha respostas; a inferência continua no executor compartilhado do Orquestrador. Ver `docs/verdades/COLMEIA.md`.
  - [implementado no código; validação de runtime pendente] Cada célula tem prévia compacta no hexágono e painel lateral com histórico ampliado, seleção de conexão IA associada, envio ao executor compartilhado /api/chat, streaming e persistência de respostas. Revisar, continuar e corrigir enviam novas solicitações. Ferramentas e escrita permanecem desligadas nesse chat.
  - [não implementado] Exportar/importar uma Colmeia completa (células, redes, conexões, funções e configurações), com referências externas tratadas e segredos excluídos por padrão.
  - [não implementado] API de configuração da Colmeia para que uma IA autorizada possa criar e organizar células, associar IAs e redes e definir conexões; toda operação deverá passar pelas políticas e validações do Grifo.

- **Grifo Agent:** coordena o ambiente, disponibiliza ferramentas e prepara o contexto.
- **IA executora:** raciocina, escolhe abordagens e realiza o trabalho autorizado.
- **Task Intelligence:** organiza objetivos, escopo, critérios, contexto e continuidade das tarefas.
- **Sentinela:** observa operações, registra evidências e acompanha alterações.
- **Memória e conhecimento:** preservam informações em bancos SQLite, árvores, índices e registros de histórico.
                
                
## CAMADA 3 : Ferramentas :
- [§1.0] GrigoAgente : Guarda informações dos arquivos Em Banco De Dados Funções e entrega de Forma Inteligente Instruções a uma I.A ou varias

- [§1.1.0] : Resumo : 
- [§1.1.1] : Gerencia As Etapas de uma tarefa e Entrega a I.A ou a varias I.A.S 
- [§1.1.1] : Orquestra varias I.A.S a uma Pasta e seus arquivos
- [§1.2] Orquestração de IAs: seleção, distribuição e acompanhamento do trabalho.
- [§1.1.0] : Resumo : 
- [§1.1.1] : Gerencia As Etapas de uma tarefa e Entrega a I.A ou a varias I.A.S 
- [§1.1.1] : Orquestra varias I.A.S a uma Pasta e seus arquivos
- [§1.2.0] : Ferramentas Usadas do Grifo Agente : 
- [§1.2.2] GIT : ### Integração com Git
O backend e o runner oferecem `git_inspect` e as rotas `/api/git/{status,diff,diff_full,diff_staged,log,branches}`, `POST /api/git/sync`, `GET /api/git/history`. A integração usa o executável Git instalado no sistema, sem dependência Rust adicional, e é estritamente somente leitura. Por segurança, a raiz do repositório precisa ser exatamente a pasta autorizada; repositórios pais ou externos são recusados. Nenhum comando arbitrário é aceito, e não há `add`, `commit`, `reset`, `clean`, `pull` ou `push` automático. Checkpoints/commits controlados com aprovação explícita ficam para uma etapa posterior.

- [§1.3] GrigoAgente : Guarda informações dos arquivos Em Banco De Dados Funções e entrega de Forma Inteligente Instruções a uma I.A ou varias
    
- [§1.3] 🐜🎩 AntHAT : Gerenciamento de tarefas:  Task Intelligence :
    Estados persistidos nesta etapa: `prepared`, `running`, `partial`, `blocked`, `completed`, `failed`, `cancelled` e `needs_user`.

- [§1.4] Handoff — Módulo de transferência e continuidade de contexto : Handoff significa transferência de responsabilidade e contexto de uma tarefa para outra IA (ou outro executor).
Responsável por:
- Criar snapshots versionados das missões.
- Converter o estado da tarefa em um formato independente de modelo.
- Preparar contexto para diferentes IAs.
- Recuperar o estado de uma missão interrompida.
- Transferir tarefas entre modelos, provedores e sessões.
- Preservar evidências, decisões e pendências.
- Evitar perda de contexto e repetição de trabalho.  


- [§2.0] : 🐙🎩 : OctopusHAT — Gerenciador de Memória e Conhecimento 
Responsável por organizar, preservar, relacionar e disponibilizar o conhecimento utilizado pelo Grifo Agent.
administra a organização do conhecimento, enquanto os bancos são estruturas de armazenamento.

- [§2.1] Memória e conhecimento:
        Preserva informações em bancos SQLite, árvores, índices e registros de histórico.
        Organiza o conhecimento do programa e dos projetos, permitindo sua recuperação e utilização pelas IAs.

- [§2.2.0] SQLite — Persistência de dados:
- [§2.2.1]**Dados do programa:** armazenados na raiz do Grifo Agent, dentro de `/Database`.
- [§2.2.2]**Dados dos projetos:** armazenados em `projeto/GrifoAgente`.
- [§2.2.3]**Histórico:** armazenado em `~/Documentos/GrifoAgente/nome-do-projeto`.
- [§2.3.0] construir e recontruir os bancos: Informações do banco dentro de `/docs/verdade/Database`:a pasta verdade é pra explicar o real funcionamento principalmente do banco de dados.
   
- [§2.3.1] Nome +sql.txt: estrutura física real do banco.
- [§2.3.2] Nome +regras.txt: regras, finalidade e responsabilidades.
- [§2.3.3] Nome +FUNCOES.txt: funções do código que interagem com o banco.



- [§3.0] : 🤖🕹️ : IA EXTERNA(S) — Execução de tarefas 

- [§4] GRIFO SENTINELA — 🛡️ Sentinela — O observador e auditor do Grifo Agent
A Sentinela não é uma IA executora. Ela é o sistema responsável por observar, registrar, verificar e documentar o trabalho realizado por outras IAs dentro do Grifo Agent.

Imagine que o Grifo seja o líder de uma orquestra. Ele entrega uma missão a uma IA executora, mas não precisa depender exclusivamente da palavra dela para saber o que aconteceu. A Sentinela acompanha o trabalho e coleta evidências.
- [§4.1.0] SENTINELA — O que a Sentinela faz?
- [§4.1.1] Observa: acompanha as ferramentas utilizadas pela IA executora e as operações realizadas.
- [§4.1.2] Registra: armazena eventos, argumentos, resultados e informações das missões.
- [§4.1.3] Audita arquivos: identifica arquivos criados, modificados ou removidos.
- [§4.1.4] Verifica alterações: utiliza hashes para comparar o estado anterior e posterior dos arquivos.
- [§4.1.5] Acompanha o SQL: registra evidências de alterações em bancos de dados.
- [§4.1.6] Acompanha funções: ajuda a identificar mudanças na estrutura do código.
- [§4.1.7] Organiza pendências: registra o que foi concluído, o que falta e o que precisa de validação.
- [§4.1.8] Prepara a retomada: permite que outra IA continue uma missão sabendo onde a anterior parou.

- [§4.2.0] Estrutura/Como funciona uma missão?
- [§4.2.1] -------------------------------------------------------------------------------------
- [§4.2.2] | 🦅 Grifo Agent : Define a missão, os objetivos e os critérios de aceitação.         |
- [§4.2.3] |        ↧
- [§4.2.4] | 🤖 IA executora : Trabalha no código, nos arquivos e nos bancos de dados.
- [§4.2.5] |        ↧
- [§4.2.6] | 🛡️ Sentinela: Observa eventos, registra evidências, compara arquivos e identifica alterações.
- [§4.2.7] |        ↧
- [§4.2.8] | 📚 Memória do Grifo: Recebe registros, propostas, resultados e informações para continuidade da missão.
-------------------------------------------------------------------------------------


 
## Mascarados 🎭 e Professores 👨‍🏫 (planejado)

Mascarados são personas de prompt sobre a IA do Grifo (Analista de Sistemas, Implementador, Revisor/QA): simples e econômicos, mas não especialistas estruturais. Professores são os mesmos papéis como módulos de software reais, com ferramentas e processos próprios e resultados verificáveis. Nenhum dos dois está implementado. Regra: nenhum módulo declara sucesso só porque o modelo disse que terminou; é preciso evidência (diff, compilação, teste, relatório).

## CAMADA 4 : Infraestrutura

- [§1.0] 
            Guarda informaçõe do progama na raiz do GrifoAgente, 
Próximas evoluções

            Guarda os dados via .sqlite 
[§2,0] 
            Orquestra varias I.A.S a uma Pasta e seus arquivos
-    




## Conhecimento relacional: árvores, genealogia e grafos

No Grifo, árvore genealógica e grafo não são ideias opostas ou sistemas separados. **Uma árvore é uma forma particular de grafo**, organizada hierarquicamente. A árvore mostra a estrutura e a origem das relações; o grafo amplia essa visão, permitindo observar conexões entre elementos de diferentes ramos e níveis.

Essa relação é importante para a arquitetura do conhecimento: cada informação pode ter uma posição na estrutura e, ao mesmo tempo, manter ligações com outras informações, arquivos, funções, conceitos e partes do projeto. Assim, o conhecimento não fica limitado a uma lista de pastas ou a uma hierarquia isolada.

A própria interface das árvores utiliza controles de **entrada e saída**, identificados visualmente pelos botões verde e vermelho, para mostrar as relações do elemento com o restante da estrutura. Eles tornam visível o fluxo das conexões: de onde uma relação chega e para onde ela segue.

A interface agora permite alternar entre a disposição hierárquica e uma visão de grafo, que reorganiza temporariamente os mesmos nós pelas conexões existentes. Também permite destacar as relações de entrada e saída de um item. A disposição anterior pode ser restaurada ao voltar para a árvore. A proposta é tratar a árvore como uma representação navegável do conhecimento e o grafo como a visão das relações que atravessam essa estrutura. As duas perspectivas trabalham juntas, conectadas à memória SQLite e ao contexto utilizado pelos modelos de IA. A relação especial **coexiste com** é simétrica e representa elementos que existem ou atuam em conjunto, sem afirmar que um depende do outro. Cada elemento mantém até cinco posições de índice/subíndice, e as relações são consultáveis pelos sentidos de entrada e saída.

> **Princípio do Grifo:** uma IA não deve apenas armazenar informações. Deve preservar e explorar a origem, as relações, as dependências e a evolução de cada conhecimento.

## IA externa e continuidade

Use `/tarefa <objetivo>` para criar e despachar uma tarefa, `/tarefas` para listar, `/continuar <id>` para entregar o contexto de uma tarefa anterior a qualquer modelo selecionado, `/handoff <id>` para salvar uma versão imutável, `/handoffs <id>` para listar versões e `/status-tarefa <id> | <estado> | [observação]` para registrar uma transição. A API oferece contexto, artefatos, histórico e handoffs versionados em `/api/work-tasks`. Com o Sentinela ativo e ferramentas habilitadas, o Grifo registra arquivos alterados e hashes antes/depois, associa missões à tarefa e revalida os hashes conhecidos antes de uma retomada. Divergências são apresentadas à IA como alertas; não são sobrescritas automaticamente. Uma sessão concluída deixa a tarefa em `partial` até revisão humana. O Context Builder atual combina objetivo, estado, histórico, missões e artefatos do Sentinela com estado Git, commits recentes, mapas da Árvore, índices lógicos e símbolos já indexados. A recuperação é somente leitura e lexical; não reconstrói índices nem garante que os dados indexados estejam atualizados.

O Grifo fornece ferramentas, permissões, contexto e memória para que modelos locais ou externos trabalhem nos arquivos como agentes. **Não é um agente de IA no sentido de ser um modelo autônomo: é o agente coordenador que permite que qualquer IA atue como agente.** O modelo escolhido mantém liberdade de raciocínio; o Grifo controla as operações no computador. A Task Intelligence já mantém tarefas, contexto de continuidade e handoffs versionados. A recuperação automática e abrangente de todo o conhecimento ainda é futura; a implementação atual consulta apenas fontes já cadastradas/indexadas e usa seleção lexical limitada.

## O que ainda NÃO existe

O orquestrador adaptativo completo, a memória com proveniência detalhada e resolução persistente de divergências, Handoff como módulo independente de modelo, Mascarados e Professores como módulos especializados, integração MCP e o scheduler completo continuam em evolução. A persistência inicial de tarefas, o Context Builder e snapshots versionados já estão implementados; dependências, cancelamento e deduplicação ainda estão pendentes. A visão de longo prazo inclui uma API local segura acessível pelo celular, integração com VS Code/VSCodium, tradução assistida de Rust para Kotlin e um editor próprio mais poderoso. Essas ideias ficam registradas para o futuro distante: não desviam as etapas atuais de fazer os modelos funcionarem e consolidar o núcleo.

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

**Para continuidade por outras IAs:** comece por [AI-HANDOFF.md](docs/AI-HANDOFF.md), que aponta para o [mapa do código](docs/regras_gerais/entrada/AI-CODE-MAP.md), o [modelo de dados SQLite](docs/regras_gerais/entrada/AI-DATA-MODEL.md) e a [referência da API](docs/regras_gerais/entrada/AI-API-REFERENCE.md).

- [Filosofia do Grifo](docs/FILOSOFIA.md)
- [Orquestrador leve — IA principal e alternativas](docs/ORQUESTRADOR-LEVE.md) — uma IA basta; alternativas não iniciam nem consomem recursos só por estarem cadastradas.
- [Orquestração, memória e democratização](docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md) — decisões acordadas, contratos propostos e etapas ainda planejadas.
- [Plano de evolução](docs/regras_gerais/entrada/PLANO-EVOLUCAO.md) · [Roadmap](docs/futuroproximo/ROADMAP.md) · [Status de implementação](docs/verdades/IMPLEMENTATION_STATUS.md)
- [Arquitetura modular](docs/ARQUITETURA-MODULAR.md) · [Executor de tarefas](docs/EXECUTOR-TAREFAS.md) · [Dados locais](docs/DADOS-LOCAIS.md)
- [SQLite](docs/SQLITE-ARCHITECTURE.md) · [Provedores](docs/PROVIDERS.md) · [Roteamento](docs/ROTEAMENTO-PROVEDORES.md) · [Limites](docs/GRIFO-LIMITES.md)
- [Mapa do código](docs/regras_gerais/entrada/AI-CODE-MAP.md) · [Modelo de dados](docs/regras_gerais/entrada/AI-DATA-MODEL.md) · [Referência da API](docs/regras_gerais/entrada/AI-API-REFERENCE.md)
- [CHANGELOG](docs/verdades/CHANGELOG.md) · [ARCHITECTURE](docs/verdades/ARCHITECTURE.md) · [VSCODE-INTEGRATION](docs/VSCODE-INTEGRATION.md) · [Projetos e leitura](docs/PROJETOS-E-LEITURA.md)

## Mascarados 🎭 e Professores 👨‍🏫 (planejado)

Mascarados são personas de prompt sobre a IA do Grifo (Analista de Sistemas, Implementador, Revisor/QA): simples e econômicos, mas não especialistas estruturais. Professores são os mesmos papéis como módulos de software reais, com ferramentas e processos próprios e resultados verificáveis. Nenhum dos dois está implementado. Regra: nenhum módulo declara sucesso só porque o modelo disse que terminou; é preciso evidência (diff, compilação, teste, relatório).

## Filosofia e arquitetura evolutiva

O lema é: **Inteligência não é fazer mais. É fazer melhor.** O Grifo combina ferramentas locais/offline, ferramentas online, bibliotecas e modelos conforme a tarefa e os recursos da pessoa. A missão inclui democratizar a capacidade de criar e preservar a intenção de quem constrói o projeto. Consulte [docs/FILOSOFIA.md](docs/FILOSOFIA.md) e [docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md](docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md).

### Memória Git no SQLite

O Grifo pode indexar até 100 commits recentes em `grifo.sqlite3` com `git_sync_history` ou `POST /api/git/sync`. O índice relaciona repositório, branch/HEAD, commit, autor, data, assunto e caminhos dos arquivos alterados, sem duplicar o conteúdo versionado. `git_history_search` e `GET /api/git/history?q=...` pesquisam assunto, autor e caminho de arquivo. A sincronização é incremental por upsert: commits já conhecidos são atualizados sem duplicação. A pesquisa só consulta o que já foi sincronizado; execute a sincronização após novos commits para atualizar o índice.

### Diff Git ligado a símbolos Rust

A ferramenta git_changed_symbols e a rota GET /api/symbols/changed?path=... comparam as linhas novas/modificadas de HEAD^..HEAD com os intervalos de declarações no índice Rust atual. Isso destaca funções e tipos cujo corpo/declaração cruza as linhas alteradas. Execute symbol_index depois de atualizar o código para o HEAD. A análise cobre somente o último commit, não lista símbolos removidos e não prova dependências semânticas; combine com symbol_impact para investigar chamadores.

### Índice de símbolos e impacto de chamadas Rust

O módulo `system/symbols.rs` indexa declarações Rust (`fn`, `struct`, `enum`, `trait`, `mod`, `type`, `const`, `static`) e referências lexicais a chamadas em `grifo.sqlite3`. O runner oferece `symbol_index` e `symbol_impact`; a API oferece `POST /api/symbols/index` e `GET /api/symbols/impact?path=...`. Reindexe após alterações. O analisador não compila nem executa código e não é um parser semântico completo: chamadas são associadas por nome, podendo haver ambiguidades entre métodos, módulos e funções homônimas. Confirme os locais antes de alterar dependências.

### Mapa de impacto Git + Árvore

A ferramenta `git_tree_impact` e a rota `GET /api/git/impact?q=...&limit=...` cruzam os caminhos dos commits já indexados com os caminhos dos nós nas árvores SQLite. Quando encontra correspondência exata dentro da pasta autorizada, retorna as funções cadastradas e as relações de entrada/saída daquele nó. A análise é somente leitura, limitada a 30 commits e 80 correspondências por consulta. Arquivos sem nó correspondente são listados separadamente. **Não infere dependências nem afirma que uma função foi alterada**: mostra relações já cadastradas para orientar a revisão. Sincronize Git e mantenha a Árvore atualizada antes de consultar.

### Integração com Git

O backend e o runner oferecem `git_inspect` e as rotas `/api/git/{status,diff,diff_full,diff_staged,log,branches}`, `POST /api/git/sync`, `GET /api/git/history`. A integração usa o executável Git instalado no sistema, sem dependência Rust adicional, e é estritamente somente leitura. Por segurança, a raiz do repositório precisa ser exatamente a pasta autorizada; repositórios pais ou externos são recusados. Nenhum comando arbitrário é aceito, e não há `add`, `commit`, `reset`, `clean`, `pull` ou `push` automático. Checkpoints/commits controlados com aprovação explícita ficam para uma etapa posterior.

### Operações de edição localizada

O backend oferece `GET /api/fs/read-range` para recuperar intervalos de linhas e `POST /api/fs/patch` para substituir um trecho exato e único de um arquivo existente. O patch exige `write: true`, respeita a pasta autorizada, verifica que o trecho aparece exatamente uma vez, cria backup com sufixo temporal e preserva as permissões do arquivo. Se o trecho não aparecer exatamente uma vez, a operação é recusada. Essas rotas são uma base de execução localizada; busca semântica de símbolos, indexação incremental e orquestração de QA continuam no roadmap.

A arquitetura admite SQLite por módulo ou bancos compartilhados. A escolha deve ser guiada por isolamento, consistência, custo de manutenção e necessidade de consultas cruzadas — não por uma regra de que tudo precisa caber em um único arquivo.

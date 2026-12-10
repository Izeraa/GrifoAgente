# Arquitetura

Descreve o que o código contém hoje. Itens planejados estão no [ROADMAP.md](ROADMAP.md).

## Módulos Rust (`src/`)

| Arquivo | Responsabilidade |
|---|---|
| `symbols.rs` | Índice lexical de declarações e referências de chamadas Rust em SQLite; análise de impacto por arquivo. |
| `main.rs` | Carrega `grifo-config.json`, inicializa o histórico e sobe o servidor em `127.0.0.1:3000`. Declara os módulos `config`, `database`, `git`, `llm`, `runner`, `server`, `tree`. |
| `config.rs` | `AgentConfig`: fonte do modelo (`provider`), `base_url`, `api_key`, `model`, `agent_folder`. Validação por fonte; aceita o campo antigo `llamafile_url`; `public()` remove a chave antes de enviar ao navegador. |
| `database.rs` | Histórico de conversa e memória Git em `grifo.sqlite3` (`chat_history`, `git_repositories`, `git_commits`, `git_commit_files`). |
| `llm.rs` | Chamada simples (sem streaming) a `{base_url}/chat/completions`, com Bearer opcional e timeout de 300 s. Usada pela análise de arquivos da Árvore. |
| `runner.rs` | Chat com ferramentas via crate `yoagent`, em SSE: `list_files`, `read_file`, `search`, `write_file`, `edit_file`, `git_inspect`, `git_sync_history`, `git_history_search` (a ferramenta `bash` não é oferecida). Limites de contexto, saída e rodadas. |
| `server.rs` | Rotas Axum, arquivos estáticos (`web/`), teste de conexão, rotas de arquivo, Git e Árvore. |
| `git.rs` | Inspeção Git, sincronização do histórico e pesquisa SQLite; comandos fixos, restritos à raiz exata da pasta autorizada. |
| `tree.rs` | Árvore do projeto: um `.sqlite` por subprojeto em `trees/`, varredura de pasta com numeração §, funções, manifesto e prompt `SendSqlite`. |

## Fluxo

```
Navegador ──HTTP──► server.rs ──► runner.rs ──► yoagent ──► modelo (SSE)
   │                    │──► llm.rs ───────────────────────► modelo (resposta única)
   │                    │──► tree.rs ──► trees/<nome>.sqlite
   │                    └──► database.rs ──► grifo.sqlite3
   │──► git.rs ──► executável Git (somente leitura)
   └─ web/ (HTML/JS/CSS servidos pelo próprio backend)
```

## Rotas principais

| Rota | Função |
|---|---|
| `GET/POST /api/config`, `POST /api/test` | Ler/salvar configuração; testar conexão (`GET {base_url}/models`) |
| `POST /api/chat` | Conversa em SSE (runner) |
| `GET/POST /api/history` | Histórico |
| `GET /api/fs/list`, `GET /api/fs/read`, `POST /api/fs/write` | Arquivos dentro da pasta autorizada |
| `GET/POST /api/trees`, `GET/PUT/DELETE /api/trees/{nome}` | Subprojetos da Árvore |
| `POST /api/trees/{nome}/rename` · `/scan` · `/analyze` · `GET .../manifest` · `.../prompt` | Operações da Árvore |
| `/api/tree/scan`, `/view`, `/manifest`, `/functions` | Compatibilidade com os comandos do Modo Grifo (subprojeto `principal` ou `?tree=`) |

## Frontend (`web/`)

- `index.html`: portal. `shared/shared.js`: chat, configurações e fonte do modelo, comuns aos dois modos.
- `grifo/`: Modo Grifo (`grifo.*`) e editor da Árvore (`arvore.*`, `shapes.js`).
- `yoagent/`: Modo Yoagent.
- `_antigos/`: arquivos legados, **sem nenhuma referência** nos arquivos ativos (verificado). Mantidos até decisão do dono.

## Segurança (resumo)

Bind somente em `127.0.0.1`; sem CORS configurado (mesma origem); sem autenticação nas rotas. Detalhes e limites: README e [docs/GRIFO-LIMITES.md](../regras_gerais/entrada/GRIFO-LIMITES.md).


## Workspace: operações localizadas de arquivo

O backend expõe duas operações adicionais para reduzir o transporte de documentos inteiros:

- `GET /api/fs/read-range?path=...&start=...&end=...`: lê um intervalo de linhas de um arquivo textual existente, respeitando o limite de leitura e a pasta autorizada.
- `POST /api/fs/patch`: recebe `path`, `expected`, `replacement` e `write: true`. Só aplica quando o trecho esperado aparece exatamente uma vez; cria backup temporal, preserva permissões e substitui o arquivo por uma versão preparada. Ocorrências zero ou múltiplas resultam em conflito, sem alteração.

Essas rotas não substituem ainda o mecanismo de ferramentas do Yoagent nem fazem análise sintática de linguagens. São primitivas determinísticas para leitura parcial e edição exata. O próximo passo é conectar o catálogo da Árvore a essas operações, localizar símbolos/funções e fornecer contexto relacionado sob demanda.

## Bancos especializados e memória compartilhada

A arquitetura não impõe um único SQLite global. O histórico, a árvore de cada subprojeto e futuros módulos podem manter bancos próprios quando isso reduzir acoplamento. Se houver múltiplos bancos, relações entre eles devem usar IDs estáveis, contratos documentados e referências verificáveis. Um catálogo central opcional pode apontar para projetos, bancos, arquivos e entidades sem duplicar desnecessariamente todo o conteúdo.

A meta é uma memória compartilhável entre modelos e módulos, não uma dependência de um modelo específico.


## Ferramentas de workspace do runner

Quando as ferramentas de leitura estão habilitadas, o runner oferece `read_range`: leitura de um intervalo de até 501 linhas em arquivos textuais de até 200 KB, retornando também o SHA-256 do arquivo inteiro para que o modelo não precise calcular nem adivinhar a versão. Quando a escrita está habilitada, oferece `patch_file`: alteração literal única em arquivo existente, com SHA-256 obrigatório, backup, revalidação do conteúdo e substituição preparada em arquivo temporário.

Essas ferramentas usam o contrato `AgentTool` do Yoagent, mas são executadas pelo adaptador do runner que mantém compatibilidade com modelos locais que solicitam ferramentas pelo formato JSON textual. O modelo recebe as descrições e parâmetros das ferramentas no prompt. Isso não significa que todos os provedores estejam usando chamadas nativas de função da API.

O patch recusa hashes desatualizados e trechos que não apareçam exatamente uma vez. As ferramentas não substituem ainda uma camada de bloqueio entre processos externos; a validação de concorrência é feita por hash antes da gravação. Os testes unitários cobrem as funções puras auxiliares, enquanto testes de integração e HTTP permanecem pendentes.


## Integração Git (somente leitura)

O módulo `git.rs` usa o executável Git do sistema por meio de argumentos fixos (sem shell), com paginação e locks opcionais desativados. Disponibiliza status, resumo de diff, diff completo, diff staged, histórico limitado a 30 commits e branches. O diretório raiz retornado por `git rev-parse` deve ser exatamente a pasta autorizada em `agent_folder`; assim o Grifo não atravessa o limite do workspace para um repositório pai. A API expõe `GET /api/git/{operation}` e o runner oferece `git_inspect`. Nenhuma operação mutável é oferecida nesta etapa.


## Diff Git ligado a símbolos Rust

symbols::changed_symbols executa git diff --unified=0 HEAD^ HEAD -- <arquivo> sem shell, remove variáveis de ambiente Git externas e limita o diff a 1 MB. Os hunks do lado novo são cruzados com line_start/line_end de code_symbols para destacar declarações atingidas. A operação exige arquivo .rs existente dentro da pasta autorizada e repositório Git. Restrição deliberada: apenas o último commit e linhas novas/modificadas; remoções puras e símbolos apagados não são listados. O índice deve representar o HEAD atual; para descobrir chamadores, use symbol_impact. Não há resolução semântica de Rust.

## Símbolos e referências Rust

`symbols.rs` percorre arquivos `.rs` na pasta autorizada (ignorando `.git`, `target`, `node_modules` e `vendor`), extrai declarações e referências de chamadas por análise lexical e persiste em `code_symbols` e `code_calls` no `grifo.sqlite3`. A reindexação substitui o índice do repositório numa transação. `symbol_impact` retorna declarações do arquivo e referências externas que usam os nomes das funções encontradas. Isso é um mapa aproximado: não resolve namespaces, traits, dispatch dinâmico, macros ou sobrecargas, e não prova uma dependência semântica. O índice só cobre Rust nesta versão. Limites: 3.000 arquivos e 1 MB por arquivo.

## Mapa de impacto Git + Árvore

`knowledge.rs` cruza os caminhos em `git_commit_files` no `grifo.sqlite3` com `tree_nodes.path` nos bancos `trees/*.sqlite`. Para cada correspondência exata e contida na pasta autorizada, recupera `tree_functions` e as relações `tree_arrows` de entrada e saída. A ferramenta `git_tree_impact` e `GET /api/git/impact` executam a consulta sob demanda em `spawn_blocking`; não criam um índice paralelo nem alteram os bancos. O resultado diferencia arquivos sem correspondência. A relação é baseada em caminhos exatos e no conhecimento já cadastrado: não há análise sintática nova, inferência automática de chamadas, nem garantia de que cada função listada foi tocada pelo commit. Limites atuais: até 30 commits consultados, 80 resultados e dependência de sincronização Git e caminhos atualizados na Árvore.

## Memória histórica Git/SQLite

A sincronização `git_sync_history` (ou `POST /api/git/sync`) lê até 100 commits recentes e seus caminhos alterados. `database.rs` mantém três tabelas relacionadas: `git_repositories` (identidade local por SHA-256 do caminho canônico, branch, HEAD e última sincronização), `git_commits` (hash, autor, data e assunto) e `git_commit_files` (relação commit ↔ caminho). O conteúdo dos arquivos não é copiado para o banco; permanece no Git/workspace. A pesquisa `git_history_search` (ou `GET /api/git/history?q=...`) localiza commits por assunto, autor ou caminho. A sincronização usa upsert para evitar duplicações e não altera o repositório. A busca consulta somente commits já indexados.


## Orquestração multi-provedor

A evolução separa registro de conexões, catálogo de modelos, adaptadores de protocolo, roteador de tarefas, sessão de execução, métricas/saúde e armazenamento de segredos. O modelo selecionado não é dono da memória nem do estado da tarefa. A política escolhida é gratuita-primeiro, com serviços pagos apenas quando habilitados explicitamente. Capacidades e custos desconhecidos permanecem desconhecidos.

O módulo providers.rs introduz os tipos de domínio e a função pura rank_candidates. Ele filtra candidatos desabilitados, indisponíveis, fora da política de custo ou incapazes de satisfazer requisitos declarados; depois ordena por nível de acesso, saúde, prioridade, latência e identificadores estáveis. Não realiza I/O, não consulta provedores, não armazena chaves e ainda não está integrado ao runner. O plano completo está em docs/PROVIDER-ORCHESTRATION.md.


## Leitura textual de arquivos pelo Sistema

A ferramenta `read_file` do executor Single IA é um adaptador: arquivos textuais regulares são resolvidos e lidos por `system::filesystem::read_text_page_streaming`, executado em `spawn_blocking`. O leitor percorre blocos de 64 KiB, suporta arquivos de até 50 MB, limita a página a 64 KiB e cada linha a 16 KiB, conta linhas totais e consulta cancelamento entre blocos. O resultado sinaliza truncamento de página e de linha. Imagens continuam no leitor especializado do Yoagent; essa exceção é deliberada enquanto o Sistema não possuir uma saída multimodal própria. Diretórios e caminhos não regulares são recusados pelo Sistema, sem delegar a validação ao Yoagent.

## Separação de armazenamento: Grifo e projetos

O armazenamento é dividido por **propriedade dos dados**, não apenas por tipo de arquivo:

1. **Dados internos do GrifoAgente** pertencem à instalação/área de dados do próprio Grifo e permanecem nela. Incluem configurações internas, conexões e metadados de provedores, histórico geral, tarefas internas, agendamentos e registros próprios da Sentinela. Esses bancos não devem ser criados dentro da pasta de um projeto escolhido.
2. **Dados estruturais de cada projeto** pertencem ao projeto e devem ficar dentro de uma pasta própria chamada `GrifoAgenteProjeto/`, criada na raiz escolhida pelo usuário. Dentro dela, os bancos SQLite ficam em `ArquivosSqlite/`. Incluem informações e configurações específicas do projeto, sua árvore estrutural (`Tree.sqlite`), arquivos, funções, caminhos locais, símbolos, índices e relações entre componentes.
3. **Documentos do Grifo relacionados ao projeto** ficam em uma pasta separada chamada `GrifoAgenteDocumentos/`, também na raiz escolhida pelo usuário. Ela é destinada a documentos e materiais de referência do Grifo referentes àquele projeto; não deve ser confundida com os bancos SQLite nem com a documentação-fonte que pertence ao próprio projeto.
4. **Histórico do projeto** fica na área de documentos do usuário, em `~/Documentos/GrifoAgenteDocumentos/nome-do-projeto/`. Esse histórico não deve ser confundido com os documentos auxiliares mantidos junto à raiz do projeto.

Exemplo ilustrativo da organização de um projeto:

```text
MeuProjeto/
├── GrifoAgenteProjeto/
│   └── ArquivosSqlite/
│       ├── Projeto.sqlite
│       ├── Tree.sqlite
│       ├── Simbolos.sqlite
│       └── ...
├── GrifoAgenteDocumentos/
│   └── ...                    # Documentos do Grifo referentes ao projeto
├── src/
├── docs/                      # Documentação que pertence ao próprio projeto
├── assets/
└── ...
```

Os nomes e a quantidade final dos bancos especializados podem evoluir conforme suas responsabilidades forem definidas. A regra não exige consolidar tudo em um único SQLite: cada banco deve ter uma função delimitada e suas relações com os demais bancos devem ser documentadas.

### Regras de propriedade e ciclo de vida

- O Grifo guarda o que pertence ao Grifo; cada projeto guarda o que pertence àquele projeto.
- A seleção ou abertura de um projeto deve permitir ao Sistema localizar ou inicializar `GrifoAgenteProjeto/` na raiz autorizada e, dentro dela, `ArquivosSqlite/` para os bancos SQLite.
- `GrifoAgenteDocumentos/` é uma área separada para documentos do Grifo referentes ao projeto; não deve receber os bancos SQLite nem substituir a pasta `docs/` que pertence ao próprio projeto.
- O histórico do projeto deve ser localizado em `~/Documentos/GrifoAgenteDocumentos/nome-do-projeto/`, separado tanto dos bancos do projeto quanto dos documentos auxiliares na raiz do projeto.
- A árvore e os índices estruturais de um projeto não devem ser gravados no banco interno global do Grifo. O banco interno pode manter referências/catálogos necessários para localizar projetos e seus bancos, sem duplicar o conteúdo pertencente ao projeto.
- Os caminhos dos bancos devem ser resolvidos por uma responsabilidade central do módulo Sistema; módulos consumidores não devem montar caminhos independentes nem presumir diretórios.
- Os dados de um projeto devem continuar acompanhando o projeto quando ele for aberto por outra instalação compatível do Grifo. Isso não significa que segredos ou configurações privadas da instalação devam ser copiados para dentro dele.
- A ausência de `GrifoAgenteProjeto/` ou de `ArquivosSqlite/` pode ser tratada como inicialização do armazenamento daquele projeto. A criação deve ser controlada e não pode sobrescrever bancos existentes.
- Não mover, apagar, renomear ou migrar bancos antigos silenciosamente. Qualquer migração de localização precisa ser explícita, preservar os dados, prever backup e manter compatibilidade durante a transição.

A especificação histórica anterior mencionava `projeto/GrifoAgente` para dados do projeto e `~/Documentos/GrifoAgente/nome-do-projeto` para o histórico. Esta decisão atualiza esses nomes: `GrifoAgenteProjeto/` substitui o antigo diretório dentro do projeto, e `GrifoAgenteDocumentos/` passa a identificar a área de documentos e histórico do Grifo. Não se deve interpretar os nomes antigos como caminhos paralelos a serem criados.

Esta seção registra a decisão arquitetural para o Modo Grifo Lego. Ela define a separação desejada; não afirma, por si só, que a descoberta, criação ou migração desses caminhos já esteja implementada.


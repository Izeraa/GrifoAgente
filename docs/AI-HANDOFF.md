# Grifo Agent — AI Handoff / Guia de Continuidade

> Documento principal para qualquer IA, desenvolvedor ou colaborador que precise entender, continuar, revisar ou recuperar o projeto.
>
> **Regra de ouro:** este documento é um mapa de entrada, não substitui a leitura do código. O código da branch/commit em uso é a fonte da verdade. Quando houver divergência, registre a divergência, investigue e corrija a documentação; não invente comportamento.



## Atualização de continuidade — 07/12/2026

O snapshot consultado antes desta atualização tinha como HEAD `245bb267f5f067676f68a24d3f8cf1e82800a0a6`. Esse SHA é apenas a base desta revisão; confira sempre o HEAD atual da `main` antes de editar.

### Memória histórica e Context Builder
- Implementação inicial em `src/history_memory.rs`; documentação funcional em [docs/MEMORIA-HISTORICA-E-CONTEXTO.md](regras_gerais/entrada/MEMORIA-HISTORICA-E-CONTEXTO.md).
- Arquivos históricos são armazenados fora do workspace do projeto, em `$XDG_DOCUMENTS_DIR/GrifoAgenteDocumentos/<projeto>/` ou, na ausência de `XDG_DOCUMENTS_DIR`, em `~/Documentos/GrifoAgenteDocumentos/<projeto>/`, com permissões privadas no Linux.
- O histórico é evidência do que foi dito/registrado, não conhecimento confirmado. A recuperação atual é lexical e limitada; não confundir diretórios criados para futuras categorias com um workflow de classificação já implementado.
- O Context Builder seleciona contexto inicial e registra auditoria do que foi selecionado/omitido. A expansão interativa solicitada pela IA ainda está pendente.
- A pasta externa não deve ser exposta automaticamente ao agente de workspace. Preservar a separação de permissões.

### Separação de armazenamento por propriedade
- Dados internos do programa pertencem à área de dados da instalação do Grifo, em sua própria estrutura `Database/`.
- Dados estruturais e bancos SQLite específicos de cada projeto ficam dentro da raiz do projeto, em `GrifoAgenteProjeto/ArquivosSqlite/`.
- `GrifoAgenteDocumentos/` é a pasta-base dos históricos na área de documentos do usuário; cada projeto possui sua subpasta. Ela não fica dentro da raiz do projeto.
- A documentação-fonte do projeto continua nas pastas que pertencem ao próprio projeto, como `docs/`; não deve ser confundida com o histórico do Grifo.
- A arquitetura detalhada e as regras de migração estão em [docs/verdades/ARCHITECTURE.md](verdades/ARCHITECTURE.md#separação-de-armazenamento-grifo-e-projetos).

### Identidade visual oficial do Grifo Client
- Mascote aprovado: Grifo cientista com óculos de cientista, jaleco branco e camisa preta por baixo; aparência modesta, sem shorts visíveis.
- Especificação: [docs/IDENTIDADE-VISUAL-GRIFO.md](regras_gerais/entrada/IDENTIDADE-VISUAL-GRIFO.md).
- A tela Modo Grifo já referencia `web/grifo/grifo-avatar.jpg`. Não afirmar que o arquivo raster foi substituído pelo novo desenho sem conferir o conteúdo real do asset. A especificação e os textos alternativos podem ser atualizados separadamente; a troca do bitmap exige o arquivo final aprovado.

### Como outra IA deve revisar
- Leia [docs/REVISAO-POR-OUTRA-IA.md](regras_gerais/entrada/REVISAO-POR-OUTRA-IA.md) antes de propor alterações.
- Trate o mantenedor como autoridade final sobre produto, prioridades e decisões. Outra IA é colaboradora/revisora; não assume propriedade nem altera objetivos silenciosamente.
- Primeiro reproduza/inspecione o problema, depois apresente evidências, impacto, correção mínima e testes. Não marque comportamento como validado apenas porque compila.
- Preserve mudanças existentes na `main`; nunca faça reset/force-push nem remova dados/arquivos sem autorização explícita.

## 1. Identidade do projeto

- Repositório: https://github.com/Izeraa/GrifoAgente
- Branch principal: `main`
- Linguagem do backend: Rust 2021.
- Interface: HTML, CSS e JavaScript servidos pelo próprio backend.
- Servidor HTTP: Axum, padrão `127.0.0.1:3000`.
- Persistência: SQLite, com bancos separados por responsabilidade.
- Agente conversacional com ferramentas: crate Yoagent.
- Objetivo central: permitir que modelos de IA trabalhem em projetos locais com contexto recuperado sob demanda, ferramentas controladas, memória relacional e evidências verificáveis.

O Grifo não é apenas uma interface para conversar com um modelo. Ele é a camada local que organiza projetos, contexto, relações, histórico, tarefas, ferramentas e acesso a diferentes modelos.

## 2. Filosofia e decisões que não devem ser perdidas

1. **Inteligência não é fazer mais. É fazer melhor.**
2. **Não precisa ser a IA mais inteligente. Precisa ser eficaz.**
3. **O Grifo não precisa ser o melhor. Precisa ser eficiente. E eficiência também é uma forma de poder.**
4. Simplicidade e robustez se complementam. Não obrigar todos os usuários a usar a solução mais complexa.
5. Modelos devem raciocinar, interpretar, planejar e resolver ambiguidades. Código Rust determinístico deve executar operações mecânicas sempre que possível, economizando tokens e recursos.
6. O contexto deve ser recuperado sob demanda. Não enviar o projeto inteiro ao modelo por padrão.
7. A memória deve preservar relações e proveniência, não apenas armazenar texto solto.
8. Árvore e grafo são perspectivas complementares. Uma árvore é uma estrutura hierárquica particular de grafo; relações transversais permitem conectar ramos diferentes.
9. Múltiplos modelos devem compartilhar o contexto e os dados do Grifo, sem depender de um único fornecedor.
10. Hardware modesto é uma condição real de projeto. O perfil padrão deve ser econômico.
11. Quantidade de agentes ou workers não é sinônimo de inteligência ou paralelismo útil.
12. Uma funcionalidade só é considerada concluída quando há evidência. Resposta do modelo, código presente, compilação, teste automatizado e teste real são níveis diferentes de confirmação.

## 3. Estado de referência desta documentação

O SHA `4cdcbf145c275b04419581e446f07a496997d591` citado em versões anteriores é apenas uma referência histórica e não representa o estado atual. A atualização de continuidade no início deste documento registra a base inspecionada mais recente antes desta revisão. Sempre confira o HEAD atual da `main` antes de trabalhar. Antes de trabalhar, confira o HEAD atual:

```bash
git status --short
git branch --show-current
git rev-parse HEAD
git log -8 --oneline --decorate
git pull --ff-only origin main
```

Se a branch principal avançou, atualize este documento e os mapas relacionados antes de assumir que os caminhos, endpoints ou comportamentos continuam iguais.

## 4. O que existe no código

### Backend e interface
- Servidor Axum e arquivos estáticos em `web/`.
- Modo Grifo: conversa e planejamento; no modo livre, ferramentas de workspace podem ser ativadas explicitamente nas configurações.
- Modo Yoagent: conversa com ferramentas controladas e resposta em streaming SSE; escrita respeita a configuração do usuário.
- Editor visual da Árvore de conhecimento.
- Gerenciador de Projetos com navegação por colunas e leitura de arquivos.
- Configuração de modelo/provedor e teste de conexão.

### Modos de trabalho da IA externa
- O chat envia `mode: "guided" | "free"` ao runner.
- **Orientado pelo Grifo** preserva a instrução de fluxo e os limites econômicos anteriores.
- **Liberdade da IA** remove o roteiro de investigação imposto, permite que o modelo escolha a sequência de ferramentas e amplia os tetos internos do runner (contexto 32.768, saída 8.192, 24 rodadas, resultado de ferramenta 20.000 caracteres).
- Esses valores não superam os limites reais do provedor ou do servidor local.
- No Modo Grifo, o modo orientado não ativa ferramentas; no modo livre, o runner respeita as opções de ferramentas e escrita. No Modo Yoagent, ferramentas seguem habilitadas e escrita respeita a configuração.
- Ambos os modos continuam sujeitos à pasta autorizada e ao catálogo de ferramentas. Não há shell arbitrário.
- A seleção é persistida no navegador; o backend mantém compatibilidade com clientes antigos, que caem no modo orientado.
- Ver `docs/MODOS-DE-TRABALHO-IA-EXTERNA.md`.

**Task Intelligence está parcialmente implementada:** a especificação está em `docs/regras_gerais/entrada/TASK-INTELLIGENCE.md`. Já existem persistência de tarefas, Task Packet, Context Builder inicial, snapshots versionados e retomada de contexto. Ainda não existe um contrato canônico de Handoff com versão de schema própria, separado do texto renderizado para o executor.

### Workspace e edição
- Leitura/listagem de arquivos dentro da pasta autorizada.
- Ferramentas Yoagent para listar, ler, pesquisar e, quando habilitado, escrever/editar.
- `read_range`: leitura de intervalo de linhas, com SHA-256 do arquivo.
- `patch_file`: substituição literal única, condicionada ao hash esperado, backup e opção de escrita.
- Rotas HTTP correspondentes de leitura por intervalo e patch.
- A ferramenta `bash` do Yoagent não é oferecida deliberadamente.

### Conhecimento e relações
- Árvore persistida em um SQLite por subprojeto.
- Nós, funções e setas direcionais.
- Relações de entrada e saída.
- Tipos de relação: `contains`, `includes`, `calls`, `depends_on`, `coexists`.
- `coexists` representa coexistência simétrica, não dependência.
- Interface pode mostrar a estrutura como árvore ou reorganizar visualmente os mesmos nós em uma visão de grafo.
- A visão de grafo é uma disposição visual temporária; não cria outra hierarquia persistida.
- Mapa de impacto Git + Árvore cruza caminhos de arquivos alterados com nós e relações já cadastrados. Não inventa dependências.

### Git e símbolos
- Inspeção Git somente leitura: status, diffs, log e branches.
- Sincronização de metadados de commits para SQLite.
- Pesquisa do histórico já sincronizado.
- Índice lexical de declarações e chamadas Rust.
- Análise lexical de impacto por arquivo e cruzamento do último diff com intervalos de símbolos.
- Não é análise semântica completa nem substitui compilador, language server ou testes.

### Projetos
- Um projeto representa uma pasta dentro da pasta de trabalho autorizada.
- Inventário e leitura textual com limites.
- Índice lexical inicial de declarações em Rust, Python, JavaScript/TypeScript, Kotlin/Java, Go e C/C++.
- Navegação por colunas e envio de arquivo selecionado à IA.
- Não move nem reorganiza arquivos físicos e não substitui a Árvore.

### Task Intelligence inicial
- `src/task_intelligence.rs` persiste tarefas de trabalho do usuário e snapshots em `Database/work_tasks.sqlite3` (via catálogo/caminhos de armazenamento); isso é separado da fila interna do scheduler em `tasks.sqlite3`.
- Campos iniciais: objetivo, modo guided/free, escopo, não-objetivos, critérios de aceitação, verificações e estado inicial.
- APIs: `POST/GET /api/work-tasks`, `GET /api/work-tasks/{id}`, `GET /api/work-tasks/{id}/packet`, `PUT /api/work-tasks/{id}/status` e `GET /api/work-tasks/{id}/status-history`.
- Estados aceitos: `prepared`, `running`, `partial`, `blocked`, `completed`, `failed`, `cancelled`, `needs_user`; transições são validadas e cada mudança manual gera histórico. Isso não comprova conclusão da execução.
- Comandos `/tarefa <objetivo>`, `/tarefas` e `/status-tarefa <id> | <estado> | [observação]` nos dois chats. `/tarefa` salva e entrega o Task Packet ao modelo na mesma chamada.
- O Context Builder inicial combina TaskSpec, histórico de estados, missões/eventos/artefatos do Sentinela, estado Git, commits recentes, mapas cadastrados da Árvore, índices lógicos e símbolos já indexados. A recuperação é somente leitura e lexical, não reconstrói índices; edição da tarefa e vínculo dos artefatos a critérios de aceitação continuam pendentes.
- Com Sentinela ativo e ferramentas habilitadas, o runner associa a missão à tarefa e registra operações/artefatos observados com hashes antes/depois. Antes da retomada, compara hashes conhecidos com o workspace e acrescenta alertas ao contexto; não sobrescreve divergências. Handoffs versionados são salvos em `work_task_handoffs`. As rotas HTTP confirmadas são `POST/GET /api/work-tasks/{id}/handoffs`; o pacote de continuidade é gerado por `context_packet_with_workspace`. Os comandos de chat descritos em versões anteriores devem ser considerados interface de prompt, não API dedicada, até validação funcional específica. Uma sessão concluída deixa a tarefa em `partial` até revisão humana.
- Especificação: `docs/regras_gerais/entrada/TASK-INTELLIGENCE.md`.

### Tarefas em segundo plano
- Scheduler com filas limitadas por classe: I/O, CPU e rede.
- Persistência de payload, estado, resultado/erro e evidências.
- Recuperação de tarefas pendentes/interrompidas no reinício.
- Único handler de tarefa registrado no snapshot inspecionado: `workspace.inventory`.
- Não confundir esse primeiro executor com o orquestrador completo planejado.

### Multi-provedor
- Cadastro de conexões em SQLite e credenciais referenciadas em arquivo local separado.
- Descoberta de IDs de modelos pelo endpoint `/models`.
- Roteamento em runtime para o chat e chamadas simples: prioriza conexões locais habilitadas; remotas só entram quando explicitamente marcadas como gratuitas; conexões pagas ou de custo remoto desconhecido são excluídas do roteamento automático atual.
- Se nenhuma conexão cadastrada for elegível, usa a configuração legada.
- Endpoint remoto exige HTTPS; HTTP é permitido em loopback.
- Ainda não há fallback automático seguro entre provedores, ledger real de cotas/uso, seleção por perfil de tarefa ou seleção dinâmica a partir do catálogo.

## 5. Arquitetura real — visão de fluxo

```text
Navegador (web/)
   |
   | HTTP / SSE
   v
server.rs (Axum: rotas, validação, estado)
   |-- runner.rs ----------> Yoagent ----------> provedor/modelo
   |                         |-- ferramentas workspace
   |                         |-- Git / histórico
   |                         |-- símbolos / impacto
   |
   |-- llm.rs -------------> chamada simples compatível com OpenAI
   |                         usada por análise da Árvore
   |
   |-- tree.rs ------------> GrifoAgente/trees/<subprojeto>.sqlite
   |-- projects.rs --------> GrifoAgente/projects.sqlite3
   |-- database.rs --------> GrifoAgente/grifo.sqlite3
   |-- provider_runtime.rs -> seleção de conexão
   |-- provider_catalog.rs -> descoberta/listagem de modelos
   |-- scheduler.rs --------> filas -> handlers -> tasks.sqlite3
   |-- git.rs / symbols.rs / knowledge.rs -> Git, índice e relações
```

`main.rs` prepara dados locais, carrega configuração, inicializa bancos, cria o scheduler econômico, registra `workspace.inventory`, restaura tarefas e inicia o servidor em loopback.

## 6. Estrutura do repositório

Consulte [docs/AI-CODE-MAP.md](regras_gerais/entrada/AI-CODE-MAP.md) para o inventário de arquivos e a responsabilidade de cada módulo.

Visão resumida:
- `src/`: backend Rust.
- `src/core/`: tipos de tarefa, orçamento de recursos e scheduler.
- `src/modules/workspace/`: inventário e Gerenciador de Projetos.
- `src/storage/`: caminhos de dados locais e repositório de tarefas.
- `web/`: frontend.
- `web/shared/`: JavaScript compartilhado entre telas.
- `web/grifo/`: Modo Grifo, Árvore e Projetos.
- `web/yoagent/`: Modo Yoagent.
- `web/_antigos/`: arquivos legados mantidos no repositório.
- `docs/`: arquitetura, limites, filosofia, provedores e status.
- `.github/workflows/rust.yml`: verificações Rust do CI.

## 7. Persistência e bibliotecas de dados

Consulte [docs/AI-DATA-MODEL.md](regras_gerais/entrada/AI-DATA-MODEL.md) para os bancos, tabelas e relações.

Diretório local esperado:
```text
GrifoAgente/
├── grifo.sqlite3
├── tasks.sqlite3
├── projects.sqlite3
├── grifo-config.json
├── grifo-secrets.json
└── trees/
    ├── <subprojeto-1>.sqlite
    └── <subprojeto-2>.sqlite
```

O diretório é criado pelo programa e recebe modo Unix 0700; arquivos de configuração e credenciais recebem 0600. Isso restringe permissões locais, mas não é criptografia.

## 8. Dependências Rust

Versões e recursos exatos estão em `Cargo.toml` e `Cargo.lock`. Não atualize dependências em massa sem motivo e sem CI.

| Dependência | Uso no projeto |
|---|---|
| `tokio` (full) | Runtime assíncrono, tarefas e I/O assíncrono |
| `axum` (json) | Servidor HTTP e rotas |
| `tower-http` (fs) | Serviço de arquivos estáticos |
| `tokio-stream` | Adaptação de canais para streaming SSE |
| `async-trait` | Traits assíncronas para handlers |
| `sha2` | Hash SHA-256 para integridade e identificação |
| `serde` (derive) | Serialização e desserialização |
| `serde_json` | Payloads, configurações e respostas JSON |
| `reqwest` (json, rustls-tls) | Chamadas HTTP a modelos e provedores |
| `yoagent` 0.27.9 | Agente, mensagens, ferramentas e integração com modelos |
| `rusqlite` 0.32 (bundled) | Persistência SQLite com SQLite bundled |

Não existe framework JavaScript listado em `Cargo.toml`; o frontend é HTML/CSS/JS. Não presumir Node como dependência de execução do servidor. Node pode ser útil para verificações de sintaxe dos arquivos JS.

## 9. API HTTP

A lista observada no `server.rs` está em [docs/AI-API-REFERENCE.md](regras_gerais/entrada/AI-API-REFERENCE.md). Antes de usar uma rota, confirme o handler e o formato exato no código. Não invente DTOs, campos ou respostas.

Famílias de rotas:
- Configuração e teste de provedor.
- Chat e histórico.
- Arquivos e patch.
- Projetos.
- Git, histórico e impacto.
- Símbolos.
- Árvores.
- Provedores e catálogo de modelos.
- Tarefas assíncronas.

## 10. Segurança — limites que precisam ser respeitados

- Servidor bind em `127.0.0.1:3000`.
- As rotas `/api/*` não têm autenticação no snapshot documentado.
- Não expor o servidor à rede, celular ou internet sem implementar autenticação, autorização, CORS restrito, proteção contra CSRF quando aplicável, rate limits e revisão de todas as rotas.
- Não habilitar comandos shell arbitrários nem reintroduzir `bash` sem sandbox real.
- Operações de arquivo devem respeitar a pasta autorizada, canonicalização e bloqueio de traversal/symlinks.
- Nunca incluir chaves em prompts, logs, respostas HTTP, documentação, commits ou exemplos reais.
- Não tratar modo 0600/0700 como criptografia.
- Não remover backups nem desativar verificação SHA-256 para “facilitar” patches.
- Git é somente leitura nesta integração. Não adicionar operações mutáveis sem confirmação explícita, diff e estratégia de recuperação.
- Revisar cuidadosamente dados locais e artefatos antes de publicar.

### Atenção sobre arquivos versionados

A organização da raiz foi atualizada em 09/12/2026: os bancos centrais versionados ficam em `Database/`, incluindo `grifo.sqlite3` e `work_tasks.sqlite3`. O arquivo `grifo-git` ainda aparece na raiz e deve ser tratado como artefato a verificar em uma auditoria própria antes de removê-lo. Não presumir que bancos versionados estão vazios ou livres de dados sensíveis; inspecionar com cuidado e nunca publicar conteúdo pessoal ou credenciais.

## 11. Perfil de hardware e limites

O projeto foi pensado para hardware modesto. O ambiente principal relatado pelo mantenedor é Kubuntu, Intel Celeron N4020, 4 GB RAM e Intel UHD 600.

Não aumentar limites sem medir memória e tempo. Alguns limites relevantes estão em:
- `runner.rs`: contexto assumido 8192 tokens, resposta 1024 tokens, até 6 rodadas de ferramentas, saída de ferramenta 6000 caracteres, idle timeout 120 s.
- `projects.rs`: até 3000 arquivos, profundidade 16, 256 KiB por arquivo e 20 MiB totais.
- `inventory.rs`: até 3000 arquivos e profundidade 16.
- `tree.rs`: até 2000 nós por varredura; prompt tem limites próprios.
- `git.rs`: saída limitada e histórico limitado.
- `provider_catalog.rs`: timeout de descoberta de 20 s.
- `llm.rs`: timeout de 300 s.

Os limites completos e suas ressalvas devem ser conferidos no código e em [docs/GRIFO-LIMITES.md](regras_gerais/entrada/GRIFO-LIMITES.md). Não assumir que constantes documentadas não mudaram.

## 12. Instalação, execução e verificação

Ambiente Linux:
```bash
# Pré-requisitos: Rust/Cargo e Git do sistema para funções Git.
cargo fmt --all -- --check
cargo check --locked
cargo test --locked

chmod +x run.sh
./run.sh
```

O menu de `run.sh` oferece iniciar, fechar, build e run. Para iniciar diretamente, o README documenta `./run.sh 1`. A interface abre em:
`http://127.0.0.1:3000`

Não assumir que um comando passou: execute e registre o resultado real. Não dizer “testado” apenas porque o código existe.

## 13. CI

O workflow `.github/workflows/rust.yml` executa verificações de formatação, `cargo check --locked` e `cargo test --locked`. Confira o estado do workflow no commit que está sendo avaliado. CI verde não substitui teste HTTP, navegador, provedor real ou validação funcional manual.

## 14. Estado atual versus futuro

### Implementado no snapshot
- Backend e interface web.
- Árvore/Grafo visual e persistência das relações.
- Gerenciador de Projetos e leitura controlada.
- Git somente leitura e memória de metadados.
- Índice lexical Rust e análise de impacto limitada.
- Executor básico de tarefas com persistência/recuperação.
- Cadastro de conexões, descoberta de catálogo e roteamento inicial em runtime.
- Operações de leitura parcial e patch com hash.

### Parcial / precisa validação mais profunda
- Integração real com provedores e diferenças entre APIs.
- Tool calling e streaming por provedor.
- Segurança completa da aplicação web.
- Testes HTTP e integração real de todos os módulos.
- Integração do catálogo de modelos ao roteador.
- Métricas de uso, cotas e saúde.
- Recuperação idempotente de tarefas com efeitos externos.
- Indexação lexical e relações entre símbolos.
- Atualização incremental real do Gerenciador de Projetos.

### Planejado, não tratar como implementado
- Fallback automático seguro entre provedores.
- Seleção de modelo por classe/perfil de tarefa.
- Medição e gerenciamento real de cotas, custos e latência.
- DAG de tarefas, cancelamento, deduplicação e prioridades.
- Módulos especializados robustos de Analista, Implementador e Revisor/QA.
- MCP.
- API local autenticada para clientes remotos/celular.
- Integração VS Code/VSCodium.
- Tradução assistida Rust → Kotlin.
- Editor próprio avançado.

O plano futuro não deve desviar a prioridade atual: consolidar o funcionamento dos modelos, roteamento, segurança, testes e núcleo.

## 15. Protocolo obrigatório para uma IA que assumir o projeto

1. Leia este arquivo inteiro.
2. Leia `README.md`, `IMPLEMENTATION_STATUS.md`, `ROADMAP.md`, `ARCHITECTURE.md` e os documentos específicos relacionados à tarefa.
3. Confirme branch, HEAD, árvore de arquivos e estado do Git.
4. Inspecione o código real dos módulos envolvidos. Não confie apenas em comentários ou documentação.
5. Identifique o comportamento atual e escreva o que será alterado antes de editar.
6. Preserve compatibilidade com configurações e bancos existentes. Migrações SQLite precisam ser seguras e testadas.
7. Faça alterações pequenas, isoladas e revisáveis. Evite reescritas grandes.
8. Não introduza dependências pesadas sem justificativa, especialmente por causa do hardware-alvo.
9. Não invente endpoints, campos, capacidades de modelos ou resultados de testes.
10. Rode `cargo fmt --all -- --check`, `cargo check --locked` e `cargo test --locked`; acrescente testes específicos.
11. Para mudanças de frontend, rode verificações JS e testes de navegador quando disponíveis.
12. Para mudanças de API, adicione testes HTTP. Para provedores, use mocks no CI e testes reais opcionais.
13. Revise segurança, limites, concorrência e migrações.
14. Atualize `IMPLEMENTATION_STATUS.md`, `ARCHITECTURE.md`, `ROADMAP.md` e os documentos específicos afetados.
15. Informe claramente: arquivos alterados, comportamento implementado, evidências, testes executados, limitações e próximos passos.
16. Não declarar tarefa concluída com base apenas na resposta do próprio modelo.

### Modelo de relatório de conclusão

```text
Objetivo:
Branch e commit base:
Arquivos alterados:
Comportamento anterior:
Comportamento novo:
Migrações de dados:
Riscos e segurança:
Testes executados:
Resultados reais:
O que não foi testado:
Limitações conhecidas:
Documentação atualizada:
Commit / PR:
```

## 16. Documentos complementares

- [Mapa do código](regras_gerais/entrada/AI-CODE-MAP.md)
- [Modelo de dados e SQLite](regras_gerais/entrada/AI-DATA-MODEL.md)
- [Referência de API](regras_gerais/entrada/AI-API-REFERENCE.md)
- [Arquitetura modular](regras_gerais/entrada/ARQUITETURA-MODULAR.md)
- [Executor de tarefas](regras_gerais/entrada/EXECUTOR-TAREFAS.md)
- [Projetos e leitura](regras_gerais/entrada/PROJETOS-E-LEITURA.md)
- [Dados locais](regras_gerais/entrada/DADOS-LOCAIS.md)
- [Orquestração de provedores](regras_gerais/entrada/PROVIDER-ORCHESTRATION.md)
- [Roteamento atual](regras_gerais/entrada/ROTEAMENTO-PROVEDORES.md)
- [Status de implementação](IMPLEMENTATION_STATUS.md)
- [Roadmap](ROADMAP.md)
- [Filosofia](regras_gerais/entrada/FILOSOFIA.md)

---

**Mensagem ao próximo modelo:** você não precisa concordar com todas as decisões anteriores. Pode propor uma arquitetura melhor, mas primeiro entenda por que o sistema chegou ao estado atual. Preserve o que funciona, prove o que afirma e não transforme possibilidades futuras em funcionalidades fictícias.


## Context Builder — atualização

O contexto de tarefas e handoffs inclui estado Git atual, commits recentes, trechos de até três mapas da Árvore selecionados lexicalmente, índices lógicos e símbolos já indexados. A consulta é somente leitura; não reconstrói índices nem altera o workspace. Consulte `docs/regras_gerais/entrada/TASK-INTELLIGENCE.md` para o comportamento e as limitações exatas.


A recuperação do Context Builder também pesquisa símbolos do índice de Projetos existente, restrita a raízes canônicas dentro da pasta autorizada e com timestamp da última indexação. A busca não atualiza índices automaticamente; resultados podem estar desatualizados.


## Fundação modular (09/12/2026)

Foram criados e registrados em `src/main.rs`:
- `src/ant_hat.rs`: contratos de intenção, propriedade e transições da missão; ainda não substitui a persistência em Task Intelligence.
- `src/handoff.rs`: contrato canônico `grifo.handoff`, com schema versionado, progresso, evidências, artefatos e referências; ainda não persiste nem converte snapshots legados.
- `src/octopus_hat.rs`: contratos de conhecimento com proveniência, distinção entre observação/declaração/inferência, validação de referências e limites de memória (512 itens, 1 MiB agregado); ainda não consulta os bancos/índices existentes.

Os módulos são fundações de domínio, não integrações completas. Não criam bancos, tabelas, endpoints ou despacho de modelos. Não presumir que já controlam o fluxo ativo. Leia `docs/verdades/FUNDACAO-MODULOS-ANTHAT-HANDOFF-OCTOPUSHAT.md` antes de conectá-los. A sequência recomendada é AntHAT ↔ Task Intelligence, Handoff ↔ `work_task_handoffs` com leitura compatível dos snapshots antigos, e OctopusHAT ↔ fontes de conhecimento já existentes.

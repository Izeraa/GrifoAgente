# Status de implementação

Legenda: **Código** = existe no repositório · **Testado** = executado com evidência · **NÃO EXECUTADO** = ninguém rodou.

## Resumo honesto

O Rust desta versão **nunca foi compilado** por quem a integrou (sem `cargo` no ambiente). Foram feitas apenas conferências estáticas (balanceamento de chaves/parênteses). O frontend foi testado em navegador automatizado contra um **servidor de teste em Python** que imita a API usando o mesmo SQL do `tree.rs`, não contra o backend Rust real.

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
| Handoff | **Não** | — | Planejado |
| Mascarados / Professores / Orquestrador | **Não** | — | Planejados |
| Grifo Bridge (VS Code/VSCodium), MCP | **Não** | — | Planejados |
| Autenticação das rotas | **Não** | — | Só `127.0.0.1` |
| Registro de origem/data na Árvore | **Não** | — | Planejado |\n| Alternância Árvore/Grafo e layout por conexões | Sim | NÃO EXECUTADO | Layout visual temporário; não cria banco nem altera a hierarquia salva |\n| Destaque de relações de entrada/saída | Sim | NÃO EXECUTADO | Realça nós e setas ligados ao item selecionado |

## Alterações recentes\n\nA interface da Árvore agora possui uma visão de grafo, com organização temporária dos nós pelas conexões existentes, alternância de volta para a disposição anterior e realce das relações de entrada e saída. A relação simétrica `coexists` é considerada nos dois sentidos. O layout do grafo não é gravado como nova hierarquia nem cria outro banco.\n\n## Verificações realizadas

`node --check` em todos os `.js`; navegador automatizado (Playwright) nas telas de Árvore, painel do item, importação `.txt`, `SendSqlite` e configurações; conferência estática de chaves/parênteses nos `.rs`; busca de segredos e de referências ao `_antigos` no frontend.


## Workspace localizado — 06/12/2026

| Item | Código | Testado | Observação |
|---|---|---|---|
| `GET /api/fs/read-range` | Sim | NÃO EXECUTADO | Lê intervalo de linhas de arquivo textual dentro da pasta autorizada; limite de 200 KB e até 501 linhas por chamada. |
| `POST /api/fs/patch` | Sim | NÃO EXECUTADO | Exige `write: true`; exige correspondência literal única; cria backup temporal, preserva permissões e substitui o arquivo preparado. |
| Busca semântica de símbolos e indexação incremental | Não | — | Roadmap. |
| Integração das operações como ferramentas nativas do modelo | Não | — | Roadmap; as rotas estão disponíveis no backend, mas o runner ainda não as invoca diretamente. |
| Catálogo central multi-banco e contratos entre módulos | Não | — | Decisão arquitetural documentada; implementação futura. |

**Importante:** as rotas de workspace foram adicionadas diretamente ao backend e conferidas no conteúdo do repositório. Ainda não foi executado `cargo fmt`, `cargo check`, `cargo test` nem teste HTTP contra o servidor Rust após esta alteração. Faça backup da pasta de projeto e valide localmente antes de habilitar escrita em tarefas reais.

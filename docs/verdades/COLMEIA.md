# Modo Colmeia

Ambiente visual para organizar **células** de trabalho e a colaboração entre IAs.
Base conceitual: conversa de 10/12/2026 (documento "Modo Colmeia — Conceito e arquitetura inicial").
Este arquivo descreve o que **existe no código**; o que ainda é pergunta aberta está no fim.

## Onde está
| Parte | Arquivo |
|---|---|
| Banco, regras e todo o SQL | `src/colmeia/store.rs` |
| Rotas HTTP `/api/colmeia/...` | `src/colmeia/routes.rs` |
| Tela (SVG) | `web/grifo/colmeia.html`, `colmeia.css`, `colmeia.js` |
| Acesso | sidebar do Modo Grifo (🐝 Modo Colmeia) ou `/colmeia` no chat |
| Banco | `Database/colmeia.sqlite3` (catálogo: `colmeia`) |
| Docs do banco | `docs/verdades/Database/colmeia+sql.txt`, `colmeia+regras.txt`, `colmeia+FUNCOES.txt` |

## Vocabulário implementado
- **Colmeia** (`colmeia_ambientes`): ambiente que reúne células, redes e conexões. Um arquivo guarda várias.
- **Célula** (`colmeia_celulas`): unidade de trabalho com título, **função** (o que faz), **índice** opcional e estado `ativa`/`arquivada`. Não é uma IA.
- **Prévia de conversa**: o grafo inclui as últimas mensagens de usuário e IA (até 180 caracteres cada) para desenhá-las de forma compacta dentro do hexágono. Clicar na célula abre seu painel lateral; o histórico integral e o chat ampliado ficam nesse painel.
- **IA** (`colmeia_celula_ias`): zero, uma ou várias por célula; a mesma IA pode estar em várias células com papéis diferentes.
- **Rede** (`colmeia_redes` + `colmeia_rede_celulas`): agrupamento lógico N:N. Uma célula participa de várias redes sem cópia; rede não é pasta.
- **Conexão** (`colmeia_conexoes`): `origem <tipo> destino`, com tipo `recebe`, `envia`, `depende_de`, `revisa` ou `colabora_com`.
- **Pedido de revisão**: numa conexão `Auditoria revisa Programação`, a célula Programação pode solicitar a revisão e enviar contexto explicitamente para Auditoria; o pedido fica registrado no histórico de compartilhamentos.

## Princípios e garantias do código
1. **Posição na tela não é lógica.** `x, y, largura, altura, cor` ficam em `colmeia_celula_layout`. Arrastar só grava aí.
2. **Nada circula por padrão.** Conexão nasce com `compartilha='nada'`. O usuário libera um tipo (mensagem, resumo, artefato, resultado, referência, seleção) e só então é possível registrar um envio, que fica em `colmeia_compartilhamentos` (de, para, tipo, conteúdo, origem, data). As referências `pedido_revisao`, `resposta_revisao:` e `avaliacao_revisao:` são reservadas aos fluxos oficiais de revisão; o compartilhamento comum não pode fabricá-las.
3. **A Colmeia coordena a execução, mas não hospeda inferência.** O painel da célula escolhe uma conexão cadastrada e envia o histórico ao executor compartilhado em /api/chat; o Orquestrador/provedor executa o modelo. A Colmeia persiste a mensagem humana, a resposta ou o erro no histórico da célula. Não existe um segundo motor de IA dentro da Colmeia. Ela organiza e registra.
4. **Uma Colmeia nunca mistura células de outra** (chaves compostas no banco).

## Decisões de modelagem (hipóteses, revisáveis)
- Quem fornece o conteúdo: `envia` → origem; `recebe`, `revisa`, `depende_de` → destino; `colabora_com` é bilateral (guardado com origem < destino).
- `depende_de` não admite ciclo; os demais admitem.
- "Modo Chat" × "Modo Single IA" não é gravado: é derivado (1 IA distinta = single_ia; 2+ = chat).
- A função pode mudar; cada mudança entra em `colmeia_celula_funcoes`.
- Célula que já compartilhou conteúdo não é excluída, só arquivada (preserva a auditoria).
- `provider_id` da IA é referência lógica a `providers.sqlite3`. O executor resolve a conexão escolhida no momento da chamada, valida habilitação, elegibilidade, endpoint, credencial e disponibilidade; não faz fallback silencioso para outra IA quando a célula escolheu explicitamente uma conexão.

## Chat ampliado e execução por célula

- [implementado no código, validação de runtime pendente] Clicar em um hexágono seleciona a célula e abre o painel lateral, que contém o chat completo, além dos metadados e redes.
- [implementado no código, validação de runtime pendente] O painel lista conexões habilitadas em /api/providers; uma conexão é associada à célula por provider_id. O usuário escolhe qual IA associada responde.
- [implementado no código, validação de runtime pendente] O envio persiste primeiro a mensagem humana e então chama o executor compartilhado POST /api/chat, passando o provider_id explícito. O executor usa as mesmas verificações de segurança e disponibilidade do catálogo de provedores. A resposta em streaming é persistida como mensagem ia; falhas são registradas como mensagem sistema.
- [implementado no código, validação de runtime pendente] O leitor SSE processa eventos mesmo quando chegam divididos entre blocos de rede e também consome o último quadro ao fim do fluxo, evitando perder o delta final.
- [implementado no código, validação de runtime pendente] O contexto enviado ao modelo inclui somente mensagens do usuário e respostas da IA; registros operacionais de erro (`sistema`) permanecem no histórico visual, mas não são apresentados como se fossem respostas do assistente.
- [implementado no código, validação de runtime pendente] Se o executor emitir `reset` após uma tentativa de provedor, o painel descarta os deltas parciais anteriores antes de receber a nova tentativa, evitando concatenar respostas duplicadas.
- [implementado no código, validação de runtime pendente] Ações de revisão, continuação e correção enviam novos prompts à IA escolhida, mantendo o histórico da célula.
- [implementado no código, validação de runtime pendente] `POST /api/colmeia/conexoes/{id}/solicitar-revisao` registra pedido na direção inversa de uma conexão `revisa`: a célula de destino solicita e a célula de origem recebe. Exige `compartilha='mensagem'`, instrução e contexto explícitos; grava em `colmeia_compartilhamentos` com `origem_ref` prefixada por `pedido_revisao`.
- [implementado no código, validação de runtime pendente] O painel da célula revisora lista os pedidos recebidos, identifica a célula solicitante e permite carregar o pedido no campo do chat. A ação não envia a mensagem nem executa IA: o conteúdo pode ser revisado/editado, e a pessoa precisa escolher explicitamente a IA revisora e clicar em Enviar.
- [implementado no código, validação de runtime pendente] Ao responder um pedido carregado, a IA escolhida precisa estar associada à célula revisora e ter conexão de provedor. O endpoint `POST /api/colmeia/compartilhamentos/{id}/responder-revisao` grava atomicamente a resposta no chat da célula revisora e cria um compartilhamento de retorno para a célula solicitante.
- [implementado no código, validação de runtime pendente] A resposta fica ligada ao pedido por `origem_ref=resposta_revisao:{pedido_id}:ia:{ia_id}`. Cada pedido aceita uma única resposta; o painel mostra pedidos pendentes/respondidos e respostas recebidas, identificando a IA pelo vínculo registrado. Não há nova tabela nem migração de schema.
- [implementado no código, validação de runtime pendente] A célula solicitante pode aceitar explicitamente uma resposta. O evento é registrado em `colmeia_compartilhamentos` com `origem_ref=avaliacao_revisao:{pedido_id}:aceita`, no sentido solicitante → revisora; a revisora também vê a aceitação no histórico. Uma resposta só pode ser aceita uma vez.
- [implementado no código, validação de runtime pendente] O painel de revisão apresenta pedidos, respostas, aceitações e rodadas de esclarecimento em uma linha do tempo encadeada. Cada nova rodada é exibida como continuação da resposta que a originou, tanto na célula solicitante quanto na revisora; as ações disponíveis respeitam o papel da célula e o estado da rodada.
- [implementado no código, validação de runtime pendente] A célula solicitante pode pedir esclarecimentos sobre uma resposta não aceita. Isso cria um novo pedido pela conexão `revisa`, inclui a resposta anterior e a dúvida no contexto e vincula a nova rodada por `origem_ref=pedido_revisao: rodada_revisao:{resposta_id}`. Cada rodada mantém seu próprio pedido e aceita uma resposta; não há tabela nova nem migração.
- O pedido de revisão não executa IA nem injeta mensagens no chat de destino. A célula revisora consulta o compartilhamento recebido e decide explicitamente quando e qual IA utilizar. Não há migração de schema.
- O chat da Colmeia usa ferramentas desligadas por padrão (tools=false, write=false). A habilitação de ferramentas por célula exige uma política própria e não é concedida implicitamente pelo chat.
- A execução escolhida não faz fallback silencioso: se a conexão selecionada estiver indisponível, a célula mostra o erro e o registra.

## Questões em aberto (do documento conceitual)
Convenção de índices · quais conexões entre células podem disparar tarefas automaticamente · autorização e seleção explícita de contexto além do tipo liberado por conexão · várias IAs em paralelo na mesma célula e conflito de respostas · integração mais profunda com AntHAT/Sentinela e continuidade entre missões.

## Como testar
Validar com `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo test` e teste manual no navegador com uma conexão local e uma conexão remota explicitamente selecionada. Os testes HTTP da Colmeia cobrem gravação, papéis, associação da IA à célula, paginação e criação/consulta de pedido de revisão; os testes do runtime cobrem a elegibilidade de conexões pagas somente quando escolhidas explicitamente. A integração ponta a ponta ainda depende de validação de runtime e navegador; não declarar o fluxo validado antes disso.

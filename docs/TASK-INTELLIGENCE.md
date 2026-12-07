# Grifo Task Intelligence — especificação de implementação

## Propósito

Transformar pedidos humanos em trabalho claro, persistente e transferível. A IA externa não deve gastar tokens redescobrindo decisões, funções e estrutura que o Grifo já conhece. Deve receber contexto suficiente e uma instrução direta para executar.

Task Intelligence não é outro agente concorrente. É uma camada do Grifo que prepara e acompanha o trabalho, usando o scheduler, SQLite, workspace, Git, índice de símbolos, Árvore e Sentinela existentes.

## Separação de responsabilidades

- **Task Planner:** estrutura o pedido sem mudar sua intenção.
- **Knowledge Resolver:** recupera decisões, relações, funções, dependências e estado já conhecidos.
- **Context Builder:** monta um pacote pequeno, rastreável e atualizado.
- **Task Dispatcher:** envia o pacote ao provedor/modelo explicitamente selecionado.
- **Sentinela:** observa operações reais, resultados e alterações, e ajuda a reconstruir o estado.
- **Rust/SQLite:** mantém estados, permissões, referências, hashes e evidências.
- **Usuário:** decide ambiguidades relevantes, permissões, custos e mudanças de escopo.

## Contrato TaskSpec

Cada tarefa persistida deve representar, no mínimo:

- identificador estável e projeto;
- objetivo original, sem paráfrase que altere a intenção;
- modo de trabalho: orientado pelo Grifo ou liberdade da IA;
- escopo permitido (pastas, arquivos, módulos e recursos);
- não-objetivos explícitos;
- passos conhecidos, sem obrigar um roteiro quando o modo livre foi escolhido;
- referências de contexto (IDs de nós, símbolos, decisões, commits e arquivos);
- critérios de aceitação;
- verificações necessárias;
- permissões de leitura/escrita e classificação de risco;
- provedor/modelo selecionado, quando conhecido;
- estado e timestamps.

Estados persistidos nesta etapa: `prepared`, `running`, `partial`, `blocked`, `completed`, `failed`, `cancelled` e `needs_user`. As transições são validadas e registradas no histórico. A atualização atual é manual; a sincronização com execução real e evidências ainda será integrada. O estado terminal deve ser sustentado por evidência; a mensagem da IA, isoladamente, não prova conclusão.

## Task Packet

O pacote enviado ao modelo deve ser compacto e conter:

1. objetivo e resultado esperado;
2. escopo e permissões reais;
3. contexto relevante, com origem e frescor;
4. decisões confirmadas e restrições;
5. trabalho já concluído e evidências;
6. pendências, bloqueios e incertezas;
7. instruções diretas;
8. não-objetivos;
9. critérios de aceitação e verificações obrigatórias;
10. formato de relato final.

O pacote não deve conter todo o repositório, todo o histórico de chat ou conteúdo bruto de arquivos sem necessidade. Quando o Grifo não souber algo, deve declarar desconhecido em vez de inventar.

## Política de escopo

O modelo recebe liberdade para escolher como resolver o pedido, mas não para redefinir silenciosamente o pedido.

Separar:
- trabalho solicitado;
- verificações necessárias para confirmar o resultado;
- sugestões adicionais;
- revisões não solicitadas.

Não executar sugestões adicionais nem refatorações fora do escopo sem autorização. Não suprimir testes ou verificações essenciais apenas para economizar tokens.

## Continuidade com o Sentinela

O Sentinela observa chamadas e resultados nos pontos de integração disponíveis. O handoff deve distinguir:

- ação tentada;
- ação concluída pela ferramenta;
- alteração confirmada no filesystem;
- teste executado e resultado;
- declaração do agente;
- interpretação ainda não confirmada.

Cada artefato deve guardar caminho relativo e hashes antes/depois quando disponíveis. Ao retomar, o Grifo confere HEAD, hashes e estado atual; se houver divergência, apresenta o conflito em vez de sobrescrever trabalho novo.

O pacote de continuidade deve permitir que uma segunda IA prossiga sem a conversa privada da primeira.

## Integração com o código existente

Antes de criar tabelas ou serviços novos, reutilizar e ampliar com migrações:
- scheduler e executor de tarefas já existentes;
- banco principal `grifo.sqlite3` para conhecimento e missões;
- banco `tasks.sqlite3` para fila de tarefas técnicas do scheduler;
- tabelas e eventos atuais do Sentinela;
- APIs e ferramentas de workspace, Git, símbolos e Árvore.

Não confundir a fila interna do scheduler com a lista de tarefas de trabalho do usuário. Os contratos podem se relacionar por IDs, mas têm ciclos de vida diferentes.

## Estado implementado e entrega incremental

Primeira fatia implementada: tabela `work_tasks` em `grifo.sqlite3`, criação/listagem/consulta, geração de Task Packet e comandos `/tarefa`, `/tarefas`, `/continuar`, `/handoff`, `/handoffs` e `/status-tarefa` nos dois chats. A segunda fatia adiciona estados explícitos (`prepared`, `running`, `partial`, `blocked`, `completed`, `failed`, `cancelled`, `needs_user`), transições validadas e histórico auditável. A criação recebe objetivo e modo; a API também aceita escopo, não-objetivos, critérios de aceitação e verificações. A tarefa ainda não tem edição de campos. O Context Builder inicial já monta um pacote determinístico com TaskSpec, histórico de estados, missões do Sentinela e artefatos observados; a recuperação semântica/dinâmica da Árvore, Git e índice de símbolos continua pendente. A associação inicial ao Sentinela já existe: quando o pacote `/tarefa` chega ao runner com ferramentas habilitadas e o Sentinela ativo, a missão recebe o ID da tarefa; o Sentinela registra a transição para `running` e, ao terminar, para `partial` ou `failed`. Uma sessão bem-sucedida não promove a tarefa automaticamente a `completed`: isso exige revisão humana das evidências. Missões interrompidas no encerramento do processo também deixam a tarefa em `partial`. Não confundir esse registro inicial com o fluxo completo de execução/continuidade.

APIs atuais: `POST /api/work-tasks`, `GET /api/work-tasks`, `GET /api/work-tasks/{id}`, `GET /api/work-tasks/{id}/packet`, `GET /api/work-tasks/{id}/context`, `POST /api/work-tasks/{id}/handoffs`, `GET /api/work-tasks/{id}/handoffs`, `PUT /api/work-tasks/{id}/status` e `GET /api/work-tasks/{id}/status-history`. Toda mudança registra a origem (`user` ou `sentinel`) e uma observação. Transições manuais registram a intenção do usuário; transições do Sentinela registram a sessão vinculada, mas não provam conclusão. Os estados terminais `completed` e `cancelled` não podem ser reabertos por uma transição comum; `failed` pode voltar a `running` para uma tentativa explícita.

1. Completar edição de TaskSpec e sincronizar estados com execução real, eventos observados e evidências do Sentinela.
2. Construir Task Packet determinístico com referências, hashes e limites de contexto.
3. Exibir prévia do pacote e permitir correção humana antes do despacho.
4. Despachar ao modelo selecionado sem troca automática de provedor.
5. [Parcial] Associar missão, eventos e arquivos alterados do Sentinela à tarefa, com hashes antes/depois e pré-verificação na retomada. Associação explícita de cada artefato a cada critério de aceitação continua pendente.
6. [x] Gerar snapshots de handoff versionados e permitir retomada por `/continuar <id>`; revalidar hashes conhecidos antes de enviar a missão ao runner.
7. Adicionar adaptadores de observação (MCP, APIs e processos autorizados) sem alegar cobertura fora deles.

## Critérios de aceite

- Uma IA paga não precisa reler o projeto inteiro nem repetir decisões conhecidas.
- Uma IA local pode usar as mesmas ferramentas, respeitando limites do hardware.
- O usuário pode escolher liberdade de abordagem ou orientação do Grifo.
- A próxima IA sabe o que foi feito, o que falta e quais evidências sustentam o estado.
- Nenhuma interpretação é promovida a fato sem proveniência.
- Falhas ou limites do Sentinela não impedem o chat e o workspace de funcionar.


## Context Builder — recuperação inicial do projeto

As rotas `GET /api/work-tasks/{id}/packet` e `GET /api/work-tasks/{id}/context`, além da criação de handoffs, recebem a pasta de trabalho configurada e acrescentam um bloco de contexto recuperado em modo somente leitura:

- estado Git atual (`status --short --branch`) e commits recentes (`log`), quando a pasta é um repositório Git válido;
- catálogo de mapas já existentes da Árvore, com seleção lexical dos até três mapas que mais coincidem com termos do objetivo;
- símbolos já existentes no índice de Projetos (nome, assinatura, arquivo e linha), limitados aos projetos cuja raiz canônica permanece dentro da pasta de trabalho autorizada; cada resultado informa quando o projeto foi indexado;
- trechos dos manifestos selecionados, limitados a um orçamento total;
- notas explícitas sobre frescor, ausência de resultados e limites da correspondência lexical.

A recuperação não faz varredura de arquivos, não reconstrói o índice de símbolos, não sincroniza histórico automaticamente e não modifica o projeto. A busca de símbolos usa apenas o índice já existente em `projects.sqlite3`; projetos sem índice atualizado podem não aparecer, e a data `last_scan` acompanha os resultados. A Árvore pode estar desatualizada; o Git representa o estado observado no momento da consulta. Correspondência lexical é uma heurística de seleção, não busca semântica nem prova de relevância. O packet informa essas limitações.

Os snapshots criados por `POST /api/work-tasks/{id}/handoffs` incluem esse contexto dinâmico. O endpoint legado de packet sem estado de configuração continua oferecendo o contexto básico, sem inventar uma pasta de trabalho.

Próxima fatia: relacionar os símbolos e mapas selecionados a hashes/frescor dos arquivos, melhorar a pontuação de relevância e apresentar uma prévia editável do packet antes do despacho.

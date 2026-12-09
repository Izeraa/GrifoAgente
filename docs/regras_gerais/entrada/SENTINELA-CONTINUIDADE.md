# Grifo Sentinela — Continuidade entre agentes

## Objetivo

O Sentinela existe para preservar a continuidade do trabalho quando uma IA executora termina, falha, é substituída ou cede lugar a outra. A analogia operacional é a de uma casa que recebe vários pintores: o Grifo autoriza o trabalho; cada pintor executa uma parte; o Sentinela observa o que ocorreu; o SQLite preserva o estado; o próximo pintor recebe instruções confiáveis para continuar sem refazer o que já foi concluído.

O Sentinela não deve depender apenas do relato produzido pela IA executora. Deve reunir evidências das operações observadas nos pontos de integração autorizados.

Quando um pacote `# Tarefa Grifo #ID` chega ao runner com ferramentas habilitadas e o Sentinela ativo, a missão é associada ao registro `work_tasks`. O Sentinela registra as transições de estado, captura caminhos de arquivos alterados pelas ferramentas mediadas pelo runner e guarda hashes SHA-256 antes/depois. Na retomada, o Grifo compara o estado atual com o último hash observado e informa divergências; não restaura nem sobrescreve arquivos automaticamente. A conclusão permanece em `partial` até que uma pessoa revise as evidências.

## Responsabilidades

1. **Observar:** registrar solicitações de ferramentas, operações, arquivos envolvidos, resultados, erros e alterações confirmadas.
2. **Reconstruir:** comparar o objetivo da missão com as evidências e identificar trabalho concluído, parcial, pendente, bloqueado ou incerto.
3. **Preservar:** armazenar decisões, restrições, descobertas, dependências e proveniência no SQLite.
4. **Preparar a continuidade:** gerar um pacote compacto e verificável para a próxima IA.
5. **Verificar:** permitir que a próxima IA confira o estado atual antes de agir, pois arquivos podem ter mudado depois da missão anterior.

## Artefatos e revalidação

Para operações de ferramentas que recebem um caminho de arquivo, o runner captura um snapshot antes e depois da execução. Quando detecta criação, alteração ou remoção, grava no SQLite o caminho relativo, ferramenta, hash SHA-256 anterior/posterior, tamanho e estado da validação. O conteúdo bruto do arquivo não é duplicado no diário.

A captura cobre somente arquivos que passam pelos pontos de ferramenta observados e respeita a pasta autorizada. Arquivos acima do limite de captura, caminhos fora do workspace e operações não mediadas não são declarados observados. A revalidação compara o último hash conhecido com o arquivo atual e marca `unchanged`, `changed`, `missing` ou `unavailable`.

## Dois níveis de memória

### Memória permanente do projeto

Contém informações que continuam relevantes entre missões: arquitetura, convenções, decisões confirmadas, dependências, estrutura, restrições e conhecimento revisado.

### Estado de continuidade da missão

Contém informações específicas do trabalho em andamento:

- objetivo e escopo autorizados;
- itens concluídos e evidências que confirmam cada conclusão;
- itens parcialmente executados;
- itens ainda pendentes;
- bloqueios, erros e tentativas relevantes;
- arquivos criados, modificados ou removidos, com hashes quando disponíveis;
- decisões tomadas e decisões ainda aguardando o usuário;
- testes executados e seus resultados reais;
- próximo passo recomendado e critérios de conclusão.

Não converter automaticamente hipótese ou interpretação do modelo em fato. Cada afirmação deve indicar sua origem e estado: observada, inferida, declarada pelo agente, confirmada por teste ou aguardando confirmação.

## Fluxo entre agentes

1. O Grifo registra o objetivo e as permissões concedidas à missão.
2. O Sentinela acompanha os eventos disponíveis por adaptadores de ferramentas e protocolos.
3. O backend Rust registra fatos observáveis e referências a evidências; não depende do modelo para registrar a operação.
4. Ao terminar ou interromper a missão, o Sentinela consolida o estado e identifica incertezas.
5. O modelo de interpretação pode sugerir um resumo estruturado, mas Rust valida referências, campos e proveniência.
6. O Grifo prepara um pacote de continuidade para a próxima IA.
7. A próxima IA recebe o objetivo, o que já foi feito, o que falta, restrições e evidências. Antes de modificar arquivos, revalida hashes/estado atual quando aplicável.
8. Novas operações atualizam o histórico sem apagar a contribuição do agente anterior.

## Modelo de dados conceitual

- **Mission:** objetivo, escopo, permissões, estado e timestamps.
- **Agent session:** identidade declarada do agente/provedor, modelo, início/fim e relação com a missão.
- **Event:** operação observada, ferramenta/protocolo, argumentos sanitizados, resultado, horário e origem.
- **Artifact:** arquivo ou recurso afetado, caminho, ação, hashes antes/depois quando conhecidos.
- **Work item:** tarefa, estado (pending, in_progress, completed, blocked, uncertain), evidências e dependências.
- **Decision:** decisão humana ou técnica, origem, justificativa e validade.
- **Handoff:** pacote versionado de continuidade, ligado à missão e ao snapshot de evidências.
- **Proposal:** interpretação do modelo aguardando revisão, sem aplicação automática ao conhecimento permanente.

Este é um modelo conceitual; não afirma que todas essas tabelas ou relações já estejam implementadas.

## Observabilidade por adaptadores

Não existe um protocolo universal de agentes. O Sentinela deve crescer por adaptadores explícitos, começando pelos caminhos já controlados pelo Grifo:

1. chamadas de ferramentas mediadas pelo runner;
2. APIs compatíveis com OpenAI e outros provedores integrados;
3. MCP e servidores de ferramentas;
4. sessões de terminal/processos iniciadas ou autorizadas pelo Grifo;
5. observação adicional do sistema de arquivos e processos, com escopo e permissões explícitos.

O Sentinela não deve alegar observar agentes externos quando suas operações não passam por um adaptador ou ponto de observação. Não deve fazer interceptação clandestina, capturar credenciais ou contornar controles de acesso. Segredos e conteúdo sensível devem ser excluídos ou redigidos por padrão.

## Integridade e segurança

- O registro de eventos deve ser escrito pelo backend, não pela IA executora.
- Uma IA executora não pode apagar ou reescrever o histórico de auditoria.
- O modelo de interpretação não recebe acesso irrestrito ao SQLite.
- Operações e resultados devem ser distinguidos: uma chamada de escrita não prova, sozinha, que o arquivo foi alterado corretamente.
- Hashes e verificações do sistema de arquivos ajudam a confirmar alterações.
- A próxima IA deve revalidar o estado atual antes de continuar.
- O Sentinela começa em modo observador; bloqueios ou aprovações de ações são uma camada posterior, configurável pelo usuário.
- Falha do modelo local não pode impedir o Grifo de executar suas funções essenciais.

## Plano de implementação

### Etapa 1 — Fundamento confiável
- ampliar os eventos atuais com sessão do agente, objetivo e resultados estruturados;
- registrar artefatos e hashes antes/depois quando disponíveis;
- [x] finalizar missões em caminhos de erro, cancelamento, desconexão e saída antecipada;
- testar o ciclo de observação com ferramentas reais do runner.

### Etapa 2 — Estado de trabalho
- [x] introduzir estados de tarefa e histórico de transições;
- [x] vincular missões do Sentinela às tarefas e atualizar estado operacional sem declarar conclusão automática;
- [x] registrar artefatos alterados por ferramentas observadas com hashes antes/depois e revalidar na retomada;
- [x] gerar handoffs versionados e pacote `/continuar`;
- introduzir itens de trabalho detalhados com evidências por arquivo e critério;
- reconstruir o que foi concluído, parcial, pendente, bloqueado ou incerto;
- distinguir declarações do agente de resultados verificados.

### Etapa 3 — Pacote de continuidade
- gerar e consultar handoffs versionados;
- oferecer ao próximo agente um contexto compacto e rastreável;
- revalidar arquivos e hashes antes de retomar;
- permitir ao usuário revisar e corrigir o pacote.

### Etapa 4 — Adaptadores
- ampliar a observação para APIs, MCP, terminais e processos autorizados;
- documentar exatamente o que cada adaptador consegue e não consegue observar;
- manter execução e observação desacopladas.

### Etapa 5 — Interface e aprendizado
- painel de missões, agentes, artefatos, pendências e handoffs;
- revisão humana das interpretações;
- integração seletiva do conhecimento confirmado à Árvore de Conhecimento.

## Critério de sucesso

Uma missão é considerada transferível quando uma segunda IA, sem depender da conversa privada da primeira, consegue entender o objetivo, identificar o que foi realmente concluído, conferir as evidências, reconhecer o que falta e continuar sem repetir trabalho já confirmado nem assumir como fato algo que ainda é incerto.

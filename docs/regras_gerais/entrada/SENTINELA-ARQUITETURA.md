# Sentinela — arquitetura e continuidade de trabalho

**Status:** implementação incremental na branch `main`. Este documento separa capacidades existentes de limites ainda não implementados.

## 1. Papel no Grifo Agent

O Grifo é o administrador central: recebe solicitações, planeja missões, seleciona IAs, distribui tarefas, consulta a memória e decide os próximos passos.

A Sentinela é o sistema interno de espionagem, observação e auditoria. O nome Sentinela foi proposto pelo assistente; a ideia original do usuário era uma inteligência com características de espiã ou hacker.

A Sentinela observa as IAs executoras, verifica evidências, registra o que aconteceu e informa ao Grifo onde cada execução parou. Ela não substitui o Grifo nem assume a autoridade de aprovar mudanças importantes.

## 2. Metáfora operacional

O Grifo é o dono da casa; a IA executora é o profissional autorizado a trabalhar; a Sentinela é a espiã que acompanha o serviço.

Se uma IA recebe a tarefa de pintar três paredes, pinta apenas a primeira e interrompe o trabalho, a Sentinela deve registrar a primeira como concluída e as outras duas como pendentes. O Grifo pode chamar outra IA e entregar a ela o contexto necessário para continuar da segunda parede.

## 3. Responsabilidades

- Observar chamadas de ferramentas realizadas durante uma missão.
- Registrar eventos, estados e horários.
- Detectar arquivos criados, modificados e removidos quando os caminhos são informados pelas ferramentas.
- Registrar hashes anteriores e posteriores dos artefatos observados.
- Revalidar os hashes antes de retomar uma tarefa.
- Associar cada execução ao provedor e ao modelo executor.
- Preservar histórico de missões, eventos, artefatos e transições de estado.
- Preparar pacotes de continuidade para outra IA.
- Analisar eventos com um modelo local e gerar propostas vinculadas a evidências.
- Ajudar a revisar SQLs, funções e estruturas internas do Grifo, sempre sob controle do Grifo.

## 4. Duas camadas de inteligência

### Verificação determinística em Rust

O código deve fazer verificações exatas sempre que possível: hashes, caminhos, existência de arquivos, consultas SQLite, estados de tarefas e resultados de testes.

### Interpretação pelo modelo

O modelo pequeno auxilia na interpretação dos eventos, classificação de observações e inferências, identificação de dúvidas e preparação de relatórios. Não deve transformar hipótese em fato nem substituir uma verificação determinística disponível.

Modelo inicial de referência:

`Qwen2.5-0.5B-Instruct-Q4_K_M.gguf`

O modelo pode ser empacotado em `.llamafile`. A arquitetura não deve depender exclusivamente desse modelo ou de um runtime específico.

## 5. Runtime local

O runtime da Sentinela agora prioriza um arquivo `.llamafile` encontrado em:

- `~/Aplicativos/llamafile/models/`
- `~/Aplicativos/llamafile/`
- `guf/`

Também aceita o caminho explícito definido por `GRIFO_SENTINEL_LLAMAFILE`.

Se não encontrar um llamafile, procura um `.gguf` em `guf/` e tenta iniciar `llama-server` como alternativa.

Arquivos APE/llamafile são iniciados via `sh`, e os argumentos `--server`, `--host` e `--port` são repassados ao executável. O gerenciador de llamafile deve preservar o marcador `...` no arquivo `.args`, pois ele permite receber argumentos adicionais.

O endereço padrão para instalações novas é `http://127.0.0.1:8081/v1`. A porta é obtida da URL local salva nas configurações. Isso separa o runtime da Sentinela de serviços que usam a porta 8080 por padrão. Se a porta estiver ocupada, o runtime não deve ser considerado iniciado.

## 6. Missões, eventos e artefatos

A implementação existente utiliza o banco principal `grifo.sqlite3` e as tabelas:

- `sentinel_missions`: sessões de observação, objetivo, estado, vínculo com tarefa e executor.
- `sentinel_events`: chamadas de ferramentas observadas e seus resultados resumidos.
- `sentinel_artifacts`: caminhos, operação, hashes antes/depois, estado e validação.
- `sentinel_proposals`: propostas produzidas pela análise do modelo, vinculadas a evidências.
- `sentinel_settings`: estado e endpoint do modelo local.
- `work_tasks`: tarefas de trabalho do Grifo.
- `work_task_status_history`: histórico de transições.
- `work_task_handoffs`: snapshots versionados para transferência de contexto.

As novas colunas `executor_provider` e `executor_model` registram qual provedor e modelo estavam trabalhando em cada missão. A inicialização adiciona essas colunas a bancos existentes sem apagar os dados anteriores.

## 7. Fluxo de execução e continuidade

1. O Grifo prepara uma tarefa com objetivo, escopo e critérios.
2. O pacote da tarefa é enviado à IA executora.
3. Quando ferramentas estão habilitadas e a Sentinela está ativa, o Grifo abre uma missão de observação.
4. Antes e depois de chamadas de ferramentas, o runner captura hashes dos caminhos explicitamente informados.
5. A Sentinela registra eventos e artefatos associados à missão.
6. Ao interromper ou terminar a execução, o estado da missão e da tarefa é atualizado.
7. Antes de retomar uma tarefa, os artefatos registrados são revalidados.
8. O pacote de continuidade inclui histórico, executor anterior, eventos resumidos, artefatos e contexto recuperado do projeto.
9. O Grifo pode criar um handoff versionado para outra IA.

A Sentinela distingue evidência observada de relato do modelo. Uma sessão encerrada normalmente não significa que a tarefa está concluída: a conclusão depende dos critérios e das verificações definidos pelo Grifo.

## 8. Endpoints relevantes

| Endpoint | Função |
|---|---|
| `GET /api/sentinel/runtime` | Estado do runtime, modelo detectado e porta |
| `POST /api/sentinel/runtime` | Iniciar ou parar runtime |
| `GET /api/sentinel/settings` | Consultar configurações |
| `PUT /api/sentinel/settings` | Salvar endpoint e modelo |
| `GET /api/sentinel/missions` | Listar missões e executores |
| `GET /api/sentinel/missions/{id}/events` | Consultar eventos |
| `POST /api/sentinel/missions/{id}/analyze` | Analisar eventos e registrar propostas |
| `GET /api/sentinel/proposals` | Consultar propostas |
| `GET /api/sentinel/tasks/{id}/continuity` | Consultar eventos, missões e artefatos de uma tarefa |

O sistema de tarefas também disponibiliza pacotes de contexto, histórico de estados e handoffs versionados.

## 9. Memória permanente e índices reconstruíveis

A memória permanente inclui histórico de conversas, decisões, tarefas, missões, relatórios, árvores de conhecimento e anotações manuais. Esses dados devem ser preservados.

Índices derivados do código, como símbolos e chamadas entre funções, podem ser reconstruídos de maneira controlada. Reindexar não pode apagar histórico, árvores ou memória manual.

Arquivos SQLite auxiliares `-wal` e `-shm` não devem ser removidos manualmente enquanto o banco estiver em uso.

## 10. Limites atuais e próximos passos

A implementação atual registra as chamadas de ferramentas e os arquivos explicitamente indicados nos argumentos dessas ferramentas. Ela ainda não é um monitor universal de qualquer processo externo: alterações feitas fora das ferramentas observadas podem não gerar eventos.

Próximas evoluções:

1. Monitoramento de alterações externas no workspace, com escopo e exclusões configuráveis.
2. Identificação semântica de funções e estruturas SQL afetadas.
3. Comparação entre critérios de aceitação e evidências coletadas.
4. Relatórios por etapa da missão, não apenas por sessão de ferramentas.
5. Interface para visualizar executores anteriores, pendências e handoffs.
6. Validação de migrações SQL em cópia/backup antes de propor aplicação.
7. Testes de integração com diferentes IAs e transferência real de uma missão.

## 11. Princípios invioláveis

- O Grifo administra; a Sentinela observa e informa.
- A Sentinela não confia cegamente no relato de uma IA.
- Toda conclusão importante deve apontar evidências.
- A memória permanente não é cache.
- Índices reconstruíveis não são memória permanente.
- Uma missão interrompida deve preservar seu progresso.
- Uma IA diferente deve conseguir continuar o trabalho.
- Alterações destrutivas exigem autorização e controle do Grifo.
- A indisponibilidade do modelo não deve apagar registros nem impedir as verificações determinísticas já disponíveis.

## 12. Objetivo final

O Grifo deve administrar uma inteligência coletiva na qual diferentes modelos possam planejar, implementar, revisar e continuar trabalhos uns dos outros.

A IA principal pensa e coordena tarefas complexas. As IAs executoras trabalham nos projetos. A Sentinela observa, verifica, registra e prepara a continuidade. O SQLite preserva a experiência. As árvores organizam o conhecimento. Os índices relacionam as estruturas. As missões mantêm o trabalho rastreável.

**O Grifo administra a inteligência coletiva. A Sentinela garante que ele nunca fique cego diante do trabalho das outras inteligências.**

# Executor modular de tarefas

O primeiro executor modular foi adicionado ao Grifo como fundação incremental. O núcleo agenda tarefas registradas; handlers especializados executam o trabalho. O modelo não é chamado para tarefas determinísticas.

## Perfil econômico

O perfil inicial usa filas limitadas e poucos workers assíncronos:
- I/O: até 2 workers.
- CPU: 1 worker, para não disputar agressivamente com um modelo local.
- Rede: 1 worker.
- Capacidade inicial de cada fila: 16 tarefas.

Esses valores são conservadores, não uma medição automática da RAM disponível. A configuração adaptativa por memória/CPU e limites configuráveis será uma etapa posterior.

## Primeira tarefa registrada

workspace.inventory examina a pasta autorizada salva na configuração do agente. Não aceita um caminho arbitrário enviado pelo cliente. Ignora .git, target, node_modules, vendor e .cache, não segue links simbólicos e limita a varredura a 3.000 arquivos e profundidade 16. Usa spawn_blocking para não bloquear o runtime async durante a varredura.

## API

Enviar uma tarefa:

    POST /api/tasks
    Content-Type: application/json

    {"kind":"workspace.inventory","payload":{}}

A resposta é HTTP 202 e contém um identificador e o estado inicial. Consultar o estado:

    GET /api/tasks/{id}

Estados atuais: queued, running, succeeded e failed.

## Persistência e recuperação

- Tarefas e payloads são gravados em `GrifoAgente/tasks.sqlite3` antes de entrar na fila.
- Estados, resultados e erros são atualizados no SQLite durante a execução.
- Resultados e erros também geram evidências em `task_evidence`, ligadas ao ID da tarefa.
- `GET /api/tasks` lista as 100 tarefas mais recentes em memória; `GET /api/tasks/{id}` consulta também o SQLite quando o item não está na memória.
- Na inicialização, tarefas que estavam `queued` ou `running` são recuperadas. As que estavam `running` voltam para `queued` e são reenfileiradas após o registro dos handlers.
- Payloads persistidos permitem retomar sem pedir ao cliente que envie a tarefa novamente. Se o handler não existir nesta versão, a tarefa é marcada como `failed` com motivo explícito.

A retomada pode repetir uma tarefa interrompida depois de um efeito externo e antes da gravação do resultado. Por isso, handlers com efeitos externos precisam ser idempotentes ou implementar deduplicação antes de serem registrados para recuperação automática.

## Limitações atuais — não confundir fundação com arquitetura concluída

- A recuperação carrega no máximo 256 tarefas recentes para a memória; o histórico completo permanece no SQLite.
- Ainda não há cancelamento, dependências DAG, deduplicação ou prioridade interativa.
- Ainda não há cancelamento, dependências DAG, retomada, deduplicação ou prioridade interativa.
- A fila é limitada, mas o controle adaptativo por pressão de memória ainda não existe.
- Só workspace.inventory está registrado; Git, indexação, contexto, provedores e validação ainda serão migrados para handlers especializados.
- O inventário retorna metadados e extensões; não lê o conteúdo dos arquivos nem faz indexação semântica.

O próximo passo é introduzir dependências entre tarefas e workers especializados para indexação e análise de impacto.

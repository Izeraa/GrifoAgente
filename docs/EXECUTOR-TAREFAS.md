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

## Limitações atuais — não confundir fundação com arquitetura concluída

- Estados e resultados vivem em memória; reiniciar o Grifo perde o histórico de tarefas.
- Ainda não há cancelamento, dependências DAG, retomada, deduplicação ou prioridade interativa.
- A fila é limitada, mas o controle adaptativo por pressão de memória ainda não existe.
- Só workspace.inventory está registrado; Git, indexação, contexto, provedores e validação ainda serão migrados para handlers especializados.
- O inventário retorna metadados e extensões; não lê o conteúdo dos arquivos nem faz indexação semântica.

O próximo passo é persistir tarefas e evidências no SQLite por meio de repositórios próprios, depois introduzir dependências entre tarefas e workers especializados para indexação e análise de impacto.

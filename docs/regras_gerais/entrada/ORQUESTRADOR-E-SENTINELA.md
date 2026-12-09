# Orquestrador e Sentinela — integração

## Orquestrador: fallback de disponibilidade

A seleção global percorre a IA principal primeiro e, em seguida, as alternativas na ordem salva. Antes de iniciar uma conversa, o backend faz uma verificação HTTP limitada a 8 segundos no endpoint `/models` de cada conexão.

- Conexões locais continuam restritas a loopback.
- Provedores remotos gratuitos podem ser usados conforme a política existente.
- Provedores pagos só entram quando foram explicitamente escolhidos como principal ou alternativa.
- Credenciais remotas continuam exigindo HTTPS.
- O fallback acontece antes de iniciar a geração. O Grifo não troca de modelo no meio de uma resposta já transmitida.
- O teste de disponibilidade não garante que o modelo aceite o prompt, tenha contexto suficiente ou conclua a geração. Falhas ocorridas depois do início do streaming ainda são reportadas, sem retry transparente.

A checagem usa autenticação Bearer; para Anthropic também envia os cabeçalhos próprios de API. Nenhum segredo é registrado nos logs.

## Sentinela: backend existente

O Sentinela já possuía backend em Rust e persistência SQLite. Não foi criado um segundo serviço. A interface agora utiliza as rotas existentes:

| Rota | Uso |
|---|---|
| `GET /api/sentinel/runtime` | Estado do runtime local e modelo detectado |
| `POST /api/sentinel/runtime` | Iniciar ou parar llamafile ou llama-server |
| `GET /api/sentinel/settings` | Ler endpoint e modelo |
| `PUT /api/sentinel/settings` | Salvar endpoint e modelo local |
| `GET /api/sentinel/missions` | Listar missões |
| `GET /api/sentinel/missions/{id}/events` | Consultar eventos e argumentos redigidos |
| `POST /api/sentinel/missions/{id}/analyze` | Analisar eventos e registrar propostas |
| `GET /api/sentinel/proposals` | Listar propostas pendentes/históricas |
| `GET /api/sentinel/tasks/{id}/continuity` | Consultar executores, eventos e artefatos de uma tarefa |

A janela apresenta runtime, configurações, missões, eventos e propostas. As propostas permanecem sujeitas à revisão humana; a API atual não oferece operações de aprovação/rejeição e a interface não simula esses controles.

## Limites conhecidos

- O runtime prioriza `.llamafile` em `~/Aplicativos/llamafile/models`, `~/Aplicativos/llamafile` ou `guf`; também aceita `GRIFO_SENTINEL_LLAMAFILE`. Se não encontrar, procura `.gguf` em `guf` e usa `llama-server` como fallback.
- Instalações novas usam `http://127.0.0.1:8081/v1` por padrão; a porta efetiva vem da URL local configurada. O runtime via llamafile é iniciado por `sh` e recebe `--server`, `--host` e `--port`, preservando o marcador `...` do arquivo `.args`.
- Cada missão registra o provedor e o modelo executor. O pacote de continuidade inclui os executores anteriores, eventos resumidos e artefatos observados.
- A análise do Sentinela exige runtime ativo e eventos registrados.
- A captura de artefatos cobre caminhos explicitamente informados às ferramentas observadas; ainda não monitora universalmente alterações externas ao runner.
- A interface não cria missões manualmente: elas são registradas pelo fluxo de chat quando ferramentas estão habilitadas e o Sentinela está ativo.
- Esta alteração foi feita por revisão estática dos fluxos e das rotas. A execução de `cargo test`, build e testes em navegador precisa ser feita no ambiente do projeto.

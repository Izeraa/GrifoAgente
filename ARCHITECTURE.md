# Arquitetura do Grifo Agent

Este documento descreve a branch main consultada em 05/12/2026.

## Inventário remoto

| Arquivo | Responsabilidade observada |
|---|---|
| src/main.rs | Inicialização, configuração, SQLite e servidor Axum |
| src/config.rs | AgentConfig e validação da URL/pasta |
| src/database.rs | Histórico SQLite |
| src/runner.rs | Yoagent, integração Llamafile, SSE e ferramentas |
| src/server.rs | Rotas HTTP, configuração, teste do modelo e arquivos |
| web/ | Interface web |
| run.sh | Menu de iniciar/parar/build/run |

Não foram encontrados src/tree.rs, src/handoff.rs ou src/llamafile.rs nesta branch. Se uma cópia local/ZIP contém esses módulos, comparar antes de sincronizar.

## Fluxo atual

1. main.rs carrega grifo-config.json, valida e inicializa SQLite.
2. Axum atende em 127.0.0.1:3000 e serve web/.
3. A interface envia POST /api/chat.
4. runner.rs cria Yoagent com ModelConfig::local e URL configurada do Llamafile.
5. Eventos são transmitidos por SSE.
6. Quando habilitadas, ferramentas Yoagent são solicitadas pelo modelo em JSON e executadas pelo Rust.
7. O histórico é carregado/salvo por /api/history.

## Rotas observadas

| Método | Rota | Uso |
|---|---|---|
| GET/POST | /api/config | Ler/salvar configuração |
| POST | /api/test | Consultar /v1/models |
| POST | /api/chat | Conversa SSE |
| GET/POST | /api/history | Histórico SQLite |
| GET | /api/fs/list | Listar pasta autorizada |
| GET | /api/fs/read | Ler arquivo autorizado |
| GET | demais caminhos | Interface estática |

## SQLite atual

database.rs cria chat_history com id, role (user/assistant), content e created_at. O carregamento limita a 60 mensagens. replace_history apaga o histórico anterior e reinsere as últimas 60 recebidas.

Isso é persistência de conversa, não memória semântica, Tree ou Handoff. Não migrar nem substituir o banco sem backup e plano de migração.

## Provedor atual

AgentConfig contém llamafile_url e agent_folder. O modelo é criado com ModelConfig::local. O teste consulta /models. Não há evidência nesta branch de seleção de Ollama, OpenAI, Anthropic, DeepSeek ou NVIDIA NIM.

A integração está em runner.rs e server.rs. Um futuro llamafile.rs pode isolar essa responsabilidade, preservando contratos e comportamento por testes.

## Limites e ferramentas

runner.rs define contexto 8.192 tokens, saída 1.024, saída de ferramenta 6.000 caracteres, até 6 rodadas e timeout de 120 segundos. server.rs limita /api/fs/read a 200.000 bytes. Esse limite HTTP não define o limite interno do ReadFileTool.

bash não é disponibilizado. Ferramentas de arquivos são restritas à pasta autorizada; escrita depende de opção explícita.

## Segurança e dados versionados

O servidor escuta em loopback. Não exponha a API sem autenticação e autorização.

A raiz remota contém .grifo.pid, grifo.log, grifo.sqlite3 e grifo-config.json. O banco pode conter conversas; a configuração pode conter caminhos e IPs da máquina. Não remova nem sobrescreva esses arquivos sem backup e confirmação. O .gitignore adicionado evita novas inclusões, mas não deixa de rastrear arquivos que já estavam versionados.

## Arquitetura futura — ainda não implementada

- Knowledge Core: SQLite único, memória compartilhada e migrações.
- Grifo Tree: conhecimento híbrido, automático e editável.
- Handoff: checkpoints, decisões, tentativas, erros e retomada.
- Adaptadores de provedores: Llamafile e futuros provedores com testes.
- Mascarados: personas de prompt, identificadas como tal.
- Professores: módulos especializados reais.
- Orquestrador: coordenação, conflitos e checkpoints.
- Extensão VS Code: cliente local fino.

Não criar bancos paralelos para Tree e Handoff. Evoluir o armazenamento atual com migrações explícitas.

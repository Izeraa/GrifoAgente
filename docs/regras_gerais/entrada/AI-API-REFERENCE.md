# Referência de API HTTP — inventário de rotas

Inventário extraído da montagem de rotas em `src/server.rs` no snapshot de referência. A lista de métodos e caminhos é observada; para campos JSON, códigos de erro, autenticação e detalhes de resposta, leia o handler correspondente. Este documento não substitui os tipos/validações do código.

Base local padrão: `http://127.0.0.1:3000`.

## 1. Configuração, provedores e chat

| Método | Rota | Handler/função |
|---|---|---|
| GET, POST | `/api/config` | Ler/salvar configuração do agente |
| POST | `/api/test` | Testar conexão com fonte de modelo |
| GET, POST | `/api/providers` | Listar/cadastrar conexão de provedor |
| DELETE | `/api/providers/{id}` | Excluir conexão |
| POST | `/api/providers/{id}/discover` | Descobrir modelos no endpoint |
| GET | `/api/providers/{id}/models` | Listar modelos descobertos |
| POST | `/api/chat` | Chat Yoagent com resposta SSE |
| GET, POST | `/api/history` | Ler/substituir histórico |

### Observações
- Configuração legada e cadastro multi-provedor coexistem.
- O roteamento em runtime consulta conexões cadastradas elegíveis e pode cair na configuração legada.
- Não há fallback automático entre provedores após uma tentativa de chat no snapshot documentado.
- Credenciais não devem aparecer em respostas ao frontend.
- O chat Yoagent recebe a conversa e flags para ativar ferramentas de leitura/escrita.

## 2. Workspace e arquivos

| Método | Rota | Função |
|---|---|---|
| GET | `/api/fs/list` | Listar arquivos |
| GET | `/api/fs/read` | Ler arquivo |
| POST | `/api/fs/write` | Escrever arquivo existente, conforme política de escrita |
| GET | `/api/fs/read-range` | Ler intervalo de linhas |
| POST | `/api/fs/patch` | Substituir trecho literal com hash esperado |

### Segurança
- Operações são limitadas à pasta de trabalho autorizada.
- A rota de patch exige `write: true`, hash SHA-256 esperado e trecho literal único.
- O patch cria backup e revalida o arquivo antes de substituir.
- Não remover canonicalização, bloqueio de traversal ou verificação de hash.
- Confira os limites em `server.rs` e `intelligence/single.rs`; limites de rota HTTP e ferramentas Yoagent não são necessariamente idênticos.

## 3. Gerenciador de Projetos

| Método | Rota | Função |
|---|---|---|
| GET, POST | `/api/projects` | Listar/cadastrar projetos |
| GET | `/api/projects/{id}` | Detalhes do projeto |
| POST | `/api/projects/{id}/refresh` | Atualizar inventário e índice |
| GET | `/api/projects/{id}/files` | Listar arquivos, com diretório opcional |
| GET | `/api/projects/{id}/file` | Ler arquivo selecionado |
| GET | `/api/projects/{id}/symbols` | Listar símbolos do projeto |

O projeto é uma pasta dentro da raiz autorizada. A leitura é somente leitura. O refresh do snapshot reindexa; não é incremental real.

## 4. Git e histórico

| Método | Rota | Função |
|---|---|---|
| GET | `/api/git/{operation}` | Inspeção Git por operação permitida |
| POST | `/api/git/sync` | Sincronizar metadados de commits para SQLite |
| GET | `/api/git/history` | Pesquisar histórico sincronizado |
| GET | `/api/git/impact` | Cruzar histórico Git com relações da Árvore |

A integração é somente leitura. A raiz Git deve corresponder exatamente à pasta autorizada. Não há comandos arbitrários, commit, reset, clean, pull ou push automáticos.

## 5. Símbolos

| Método | Rota | Função |
|---|---|---|
| POST | `/api/symbols/index` | Construir/atualizar índice lexical Rust |
| GET | `/api/symbols/impact` | Consultar impacto lexical por arquivo |
| GET | `/api/symbols/changed` | Símbolos que cruzam linhas alteradas no diff do último commit |

O índice é lexical e precisa ser atualizado após alterações. Não resolve completamente namespaces, traits, métodos homônimos, macros ou dispatch dinâmico. A consulta de símbolos alterados é limitada ao último commit e não deve ser tratada como prova semântica.

## 6. Árvore

| Método | Rota | Função |
|---|---|---|
| GET, POST | `/api/trees` | Listar/criar subprojetos |
| GET, PUT, DELETE | `/api/trees/{name}` | Ler/salvar/excluir subprojeto |
| POST | `/api/trees/{name}/rename` | Renomear subprojeto |
| GET | `/api/trees/{name}/manifest` | Gerar manifesto |
| POST | `/api/trees/{name}/analyze` | Analisar funções com IA |
| GET | `/api/trees/{name}/prompt` | Montar prompt/contexto da Árvore |
| POST | `/api/trees/{name}/scan` | Varrer pasta |
| POST | `/api/tree/scan` | Rota de compatibilidade para varredura |
| GET | `/api/tree/view` | Rota de compatibilidade para visualização |
| GET | `/api/tree/manifest` | Rota de compatibilidade para manifesto |
| GET | `/api/tree/functions` | Rota de compatibilidade para funções |

Cada subprojeto tem seu banco SQLite. Consulte `src/system/tree.rs` e `docs/SQLITE-ARCHITECTURE.md` para schema e semântica de relações.

## 7. Tarefas em segundo plano

| Método | Rota | Função |
|---|---|---|
| GET, POST | `/api/tasks` | Listar/submeter tarefas |
| GET | `/api/tasks/{id}` | Consultar tarefa |

Exemplo documentado:
```json
{
  "kind": "workspace.inventory",
  "payload": {}
}
```

Estados atuais: `queued`, `running`, `succeeded`, `failed`. Apenas handlers registrados podem ser submetidos. No snapshot, o handler registrado na inicialização é `workspace.inventory`.

## 8. Como verificar contrato exato

Antes de implementar cliente ou alterar frontend:
```bash
# Localizar montagem de rotas
rg -n 'route\(|nest\(|merge\(' src/server.rs

# Encontrar handlers e tipos de request/response
rg -n 'async fn |struct .*Request|struct .*Response|Json<' src/server.rs src

# Encontrar consumidores no frontend
rg -n 'fetch\(|/api/' web
```

Para cada rota alterada, documente:
- método e caminho;
- autenticação/autorização (atualmente não há autenticação global);
- query/path/body;
- resposta de sucesso;
- respostas de erro;
- limites;
- efeitos colaterais;
- testes automatizados.

## 9. Segurança geral da API

O servidor escuta em loopback, mas isso não equivale a autenticação. As rotas `/api/*` não têm autenticação no snapshot. Não alterar o bind para `0.0.0.0` nem expor via túnel/rede sem projetar e testar autenticação, autorização, CORS, rate limits e proteção de operações sensíveis.

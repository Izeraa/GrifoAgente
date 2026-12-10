# Fontes e roteamento de modelos

Este documento descreve o suporte de configuração legado e a evolução multi-provedor. Não confundir cadastro, descoberta de modelos, roteamento e fallback: são capacidades diferentes.

## Fontes reconhecidas pela configuração

O código em `config.rs` reconhece fontes Llamafile, Ollama, OpenAI, Anthropic, DeepSeek, NVIDIA NIM e endpoint remoto compatível com OpenAI. A compatibilidade real de payload, autenticação, streaming e tool calling deve ser validada por provedor/modelo.

| Fonte | Endpoint padrão ou exemplo | Autenticação | Observação |
|---|---|---|---|
| llamafile | endpoint local informado pelo usuário, normalmente com `/v1` | normalmente nenhuma | Modelo local |
| ollama | `http://localhost:11434/v1` | normalmente nenhuma | Endpoint OpenAI-compatible |
| openai | `https://api.openai.com/v1` | Bearer | API direta |
| anthropic | `https://api.anthropic.com/v1` | cabeçalhos específicos | Não presumir compatibilidade completa com fluxo OpenAI |
| deepseek | `https://api.deepseek.com` | Bearer | Modelo deve corresponder ao catálogo atual do serviço |
| nvidia | `https://integrate.api.nvidia.com/v1` | Bearer | Modelo no formato indicado pelo catálogo NVIDIA |
| remote | definido pelo usuário | conforme provedor | Para endpoints compatíveis, por exemplo agregadores e serviços de inferência |

## Cadastro multi-provedor já implementado

O Grifo permite cadastrar múltiplas conexões em `provider_connections`. Os dados não secretos ficam no banco principal `GrifoAgente/grifo.sqlite3`; credenciais ficam em `GrifoAgente/grifo-secrets.json`, referenciadas por `secret_ref`.

Rotas:
- `GET/POST /api/providers`
- `DELETE /api/providers/{id}`
- `POST /api/providers/{id}/discover`
- `GET /api/providers/{id}/models`

A descoberta consulta `{base_url}/models` e registra IDs/nomes no catálogo `provider_models`. A presença de um modelo na resposta não comprova preço, capacidade de tool calling, streaming, visão ou contexto. Campos desconhecidos permanecem desconhecidos.

## Roteamento em runtime — comportamento atual

O chat principal e as chamadas simples de modelo consultam conexões cadastradas por meio de `intelligence/providers/runtime.rs`:
1. Conexões habilitadas são consideradas por prioridade configurada.
2. Conexões locais podem ser usadas mesmo com custo marcado como desconhecido.
3. Conexões remotas só são elegíveis quando explicitamente marcadas como `free`.
4. Conexões remotas pagas ou com custo desconhecido são excluídas da seleção automática atual.
5. Conexões sem modelo, sem chave remota ou com endpoint inseguro são ignoradas.
6. Endpoint remoto exige HTTPS; HTTP é aceito somente em loopback.
7. Se nenhuma conexão cadastrada for elegível, o Grifo usa a configuração legada.

Detalhes: [ROTEAMENTO-PROVEDORES.md](ROTEAMENTO-PROVEDORES.md).

## O que ainda não existe

- Fallback automático para outro provedor após erro de uma tentativa.
- Classificação completa de falhas transitórias, rate limits, autenticação e configuração.
- Ledger real de uso, tokens, custo, latência, saúde e reset de cotas.
- Seleção do modelo a partir de `provider_models` por perfil de tarefa.
- Roteamento especializado por chat, planejamento, implementação, revisão ou visão.
- Garantia de preservação de estado e prevenção de efeitos duplicados em retries.

O módulo `intelligence/providers/mod.rs` já contém tipos de capacidade, saúde, custo, requisitos e ranking determinístico. Isso não significa que o ranking já esteja ligado ao caminho real de execução do runner.

## Segurança

- Nunca colocar API Keys em prompts, logs, respostas ao navegador ou banco de dados não destinado a segredos.
- O arquivo de credenciais recebe permissão 0600 em Unix, mas não é criptografado.
- Não marcar um endpoint remoto como gratuito sem verificar as condições reais do plano.
- Não repetir automaticamente uma chamada que pode ter executado ferramentas com efeitos colaterais.
- Não expor o servidor local sem autenticação e autorização.

## Testes necessários

Usar servidores HTTP simulados no CI para testar autenticação, headers, modelos, payloads, streaming, tool calling, timeouts, rate limits e respostas inválidas. Testes com chaves reais devem ser manuais/opcionais e nunca exigir segredo no CI.

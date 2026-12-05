# Fontes de modelo

Todas usam o protocolo OpenAI (`/chat/completions`, `GET /models`). **Nenhuma foi testada com servidor real.**

| `provider` | Endereço padrão | Autenticação | Exige modelo | Situação |
|---|---|---|---|---|
| `llamafile` | (você informa, termina em `/v1`) | nenhuma | não (`local`) | Código; era o único caminho do projeto original |
| `ollama` | `http://localhost:11434/v1` | nenhuma | sim | Código; teoricamente compatível |
| `openai` | `https://api.openai.com/v1` | Bearer | sim | Código; teoricamente compatível |
| `anthropic` | `https://api.anthropic.com/v1` | Bearer + `x-api-key` + `anthropic-version` no teste de conexão | sim | Código; usa a camada de compatibilidade OpenAI da Anthropic (documentada como recurso de teste) |
| `deepseek` | `https://api.deepseek.com` | Bearer | sim | Código; nomes de modelo mudam: use *Listar modelos* |
| `nvidia` | `https://integrate.api.nvidia.com/v1` | Bearer (`nvapi-…`) | sim | Código; modelo no formato `empresa/modelo` |
| `remote` | (você informa) | Bearer | sim | Código; ex.: OpenRouter, Groq |

## Regras de validação (`config.rs`)
`llamafile` e `ollama` exigem `/v1` no fim; as fontes com chave exigem `https://` (ou `http://localhost`/`127.0.0.1`), API Key e modelo. Campo de chave vazio ao salvar mantém a chave já gravada.

## Onde cada caminho é usado
- Chat com ferramentas (Yoagent, SSE): `runner.rs` → `ModelConfig::local(base_url, modelo)` + chave. Suporte a *tool calling* e a streaming depende do provedor e do modelo; **não verificado**.
- Análise de arquivos da Árvore: `llm.rs` (sem streaming, timeout 300 s).
- Teste de conexão e lista de modelos: `server.rs`.

## Segurança das chaves
Gravadas só em `grifo-config.json` (permissão 600 em Linux); a API `GET /api/config` devolve apenas `api_key_set: true/false`; o código não registra a chave em log. O arquivo não deve ser versionado.

## A testar (por provedor)
Autenticação, erro HTTP legível, limite de taxa, *tool calling* no Yoagent, streaming, tamanho de contexto.

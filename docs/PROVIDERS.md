# Fontes de modelo

Esta página distingue o suporte atual de configuração da futura orquestração multi-provedor. O código atual mantém uma única fonte ativa por vez; ainda não há cadastro simultâneo, roteamento automático ou fallback. Nenhum provedor foi validado com servidor real.

## Fontes reconhecidas atualmente

Todas usam o protocolo OpenAI (/chat/completions, GET /models) no caminho atual, com diferenças de compatibilidade que ainda precisam ser verificadas.

| provider | Endereço padrão | Autenticação | Exige modelo | Situação |
|---|---|---|---|---|
| llamafile | (você informa, termina em /v1) | nenhuma | não (local) | Código; era o único caminho do projeto original |
| ollama | http://localhost:11434/v1 | nenhuma | sim | Código; teoricamente compatível |
| openai | https://api.openai.com/v1 | Bearer | sim | Código; teoricamente compatível |
| anthropic | https://api.anthropic.com/v1 | Bearer + x-api-key + anthropic-version no teste de conexão | sim | Código; usa camada compatível; fluxo de chat/tool calling ainda precisa validação |
| deepseek | https://api.deepseek.com | Bearer | sim | Código; nomes de modelo mudam: use Listar modelos |
| nvidia | https://integrate.api.nvidia.com/v1 | Bearer (nvapi-…) | sim | Código; modelo no formato empresa/modelo |
| remote | (você informa) | Bearer | sim | Código; pode atender endpoints compatíveis, por exemplo Groq e OpenRouter |

## Regras de validação atuais (config.rs)

llamafile e ollama exigem /v1 no fim; as fontes com chave exigem https:// (ou http://localhost/127.0.0.1), API Key e modelo. Campo de chave vazio ao salvar mantém a chave já gravada.

## Onde cada caminho é usado

- Chat com ferramentas (Yoagent, SSE): runner.rs → ModelConfig::local(base_url, modelo) + chave. Suporte a tool calling e streaming depende do provedor e do modelo; não verificado.
- Análise de arquivos da Árvore: llm.rs (sem streaming, timeout 300 s).
- Teste de conexão e lista de modelos: server.rs.

## Segurança atual das chaves

Gravadas só em grifo-config.json (permissão 600 em Linux); a API GET /api/config devolve apenas api_key_set: true/false; o código não registra a chave em log. O arquivo não deve ser versionado.

## Próxima arquitetura

A evolução está especificada em PROVIDER-ORCHESTRATION.md. O objetivo é cadastrar várias conexões simultâneas, descobrir modelos, registrar capacidades e saúde, escolher modelos por tarefa e aplicar fallback seguro. A política escolhida é gratuitos primeiro, pagos permitidos no futuro por configuração explícita. O primeiro módulo de domínio já introduz tipos de capacidade, saúde, custo e uma ordenação determinística testável; ele ainda não está ligado ao runner nem persiste o catálogo.

## A testar por provedor

Autenticação, erro HTTP legível, rate limit, tool calling no Yoagent, streaming, tamanho de contexto, consumo reportado e diferenças de payload. Testes CI devem usar servidores HTTP simulados; chaves reais ficam em testes manuais opcionais.

# Catálogo de modelos por conexão

O Grifo agora oferece descoberta de modelos para conexões que exponham o endpoint compatível com OpenAI `GET /models`.

## Rotas

- `POST /api/providers/{id}/discover`: testa autenticação/conectividade consultando `/models`, atualiza o catálogo SQLite e devolve a lista descoberta.
- `GET /api/providers/{id}/models`: consulta o catálogo persistido.

A credencial é lida do arquivo local de segredos e enviada como Bearer token. Ela nunca é devolvida na resposta. O endpoint tem timeout de 20 segundos.

## Catálogo

A tabela `provider_models` guarda ID, nome, conexão, classificação de acesso e capacidades. IDs e nomes vêm da resposta do provedor. Preço e capacidades começam como desconhecidos (NULL); descobrir um modelo não prova que seja gratuito nem que suporte streaming, visão ou tool calling.

## NVIDIA NIM

Para uma conexão NVIDIA, use:
- Provider: `nvidia`
- Tipo: `direct`
- Base URL: `https://integrate.api.nvidia.com/v1`
- Credencial: sua NVIDIA API key
- Modelo: escolha um ID retornado pela descoberta.

A descoberta depende de a conta/endpoint permitir `GET /models`. Se o serviço negar essa rota, a resposta informa a falha sem marcar a conexão como funcional.

## Limitações desta entrega

- Compatível com provedores que implementem `GET /models` no formato `{ "data": [{ "id": "..." }] }`.
- Ainda não executa chat pelo catálogo multi-conexão; o runner atual permanece usando a configuração legada `grifo-config.json`.
- Não consulta preços, cotas nem capacidades automaticamente.
- O teste confirma apenas que a rota de modelos respondeu; não garante que cada modelo aceite chat ou ferramentas.
- Integração com VS Code/editor é independente e não é requisito para usar o Grifo.

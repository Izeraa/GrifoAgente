# Roteamento multi-provedor em runtime

## O que esta etapa ativa

O chat principal e as chamadas simples de análise passam a consultar as conexões cadastradas em `provider_connections` antes de usar a configuração legada.

Ordem:
1. SQLite devolve conexões pela prioridade configurada (maior primeiro; ID como desempate).
2. Conexões locais habilitadas são elegíveis mesmo quando o custo está como desconhecido.
3. Conexões remotas só são elegíveis quando o usuário marcou explicitamente o acesso como `free`.
4. Conexões pagas, remotas com custo desconhecido, sem modelo, sem chave ou com endpoint inseguro são ignoradas.
5. Se nenhuma conexão cadastrada for elegível, o Grifo usa a configuração legada de `grifo-config.json`.

O endpoint deve ser HTTPS para serviços remotos. HTTP é aceito somente em loopback (localhost, 127.0.0.1 ou ::1). Credenciais são lidas do arquivo local de segredos e nunca retornadas ao navegador nem colocadas no prompt.

## Configuração

Cadastre a conexão normalmente em `/api/providers`, defina o modelo desejado e habilite-a. Para provedores remotos, marque `access_tier: "free"` somente se o plano realmente permitir uso gratuito. A prioridade maior tem precedência entre conexões elegíveis.

Para Ollama e outros servidores locais, use `kind: "local"`, endpoint OpenAI-compatible (por exemplo `http://localhost:11434/v1`) e nome exato do modelo.

## Limites deliberados desta entrega

- O roteador seleciona uma conexão por chamada; ainda não mede cotas, preço real, latência nem saúde.
- A descoberta de `/models` continua separada da escolha do modelo: o campo `model` da conexão é a seleção efetiva.
- Fallback automático entre provedores ainda não é ativado. O chat pode executar ferramentas que alteram arquivos; repetir automaticamente uma rodada depois de uma falha ambígua poderia duplicar efeitos. O fallback exige estado de execução/idempotência e classificação de falhas por tentativa.
- Tool calling nativo não é exigido: o Grifo mantém seu protocolo de ferramentas por texto JSON.
- Conexões remotas gratuitas são uma declaração explícita do usuário, não uma confirmação automática do plano ou da cota.

## Testes

Testes unitários cobrem elegibilidade de conexão local, exclusão de planos pagos/desconhecidos, conexões desabilitadas/modelo vazio e validação do endpoint. A CI continua responsável por `cargo fmt`, `cargo check` e `cargo test`.

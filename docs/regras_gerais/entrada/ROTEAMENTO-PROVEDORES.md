# Roteamento multi-provedor em runtime

## O que esta etapa ativa

O chat principal e as chamadas simples de análise consultam as conexões cadastradas em `provider_connections` antes de usar a configuração legada.

Ordem:
1. SQLite devolve conexões pela prioridade configurada (maior primeiro; ID como desempate).
2. Conexões classificadas como locais só são elegíveis quando o host do endpoint é loopback: `localhost`, `127.0.0.1` ou `::1`. O nível de custo pode ser desconhecido porque a conexão local não representa, por si só, um serviço remoto pago.
3. Conexões remotas só são elegíveis quando o usuário marcou explicitamente o acesso como `free`.
4. Conexões pagas, remotas com custo desconhecido, sem modelo, sem chave ou com endpoint inseguro são ignoradas.
5. Se nenhuma conexão cadastrada for elegível, o Grifo usa a configuração legada de `grifo-config.json`.

Endpoints remotos devem usar HTTPS. HTTP é aceito somente em loopback. Credenciais são lidas do arquivo local de segredos e nunca retornadas ao navegador nem colocadas no prompt.

A classificação `kind: "local"` não é suficiente isoladamente: o endpoint também precisa apontar para loopback. Isso impede que um serviço remoto seja tratado como local para contornar a política de custo.

## Configuração

Cadastre a conexão normalmente em `/api/providers`, defina o modelo desejado e habilite-a. Para provedores remotos, marque `access_tier: "free"` somente se o plano realmente permitir uso gratuito. A prioridade maior tem precedência entre conexões elegíveis.

Para Ollama e outros servidores locais no mesmo computador, use `kind: "local"`, endpoint OpenAI-compatible em loopback (por exemplo `http://localhost:11434/v1`) e nome exato do modelo.

## Limites deliberados desta entrega

- O roteador seleciona uma conexão por chamada; ainda não mede cotas, preço real, latência nem saúde.
- A descoberta de `/models` continua separada da escolha do modelo: o campo `model` da conexão é a seleção efetiva.
- Fallback automático entre provedores ainda não é ativado. O chat pode executar ferramentas que alteram arquivos; repetir automaticamente uma rodada depois de uma falha ambígua poderia duplicar efeitos. O fallback exige estado de execução/idempotência e classificação de falhas por tentativa.
- Tool calling nativo não é exigido: o Grifo mantém seu protocolo de ferramentas por texto JSON.
- Conexões remotas gratuitas são uma declaração explícita do usuário, não uma confirmação automática do plano ou da cota.
- O roteador atual ainda não escolhe modelos por perfil de tarefa nem adapta seleção ao orçamento de CPU/RAM.

## Testes

Testes unitários cobrem elegibilidade de conexão local em loopback, recusa de conexão classificada como local apontando para host remoto, exclusão de planos remotos pagos/desconhecidos, conexões desabilitadas/modelo vazio e validação do endpoint. A CI deve executar `cargo fmt`, `cargo check` e `cargo test`; consulte a execução correspondente ao commit.

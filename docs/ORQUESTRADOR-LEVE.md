# Orquestrador leve — IA principal e alternativas

## Decisão de produto

O orquestrador é o **líder da orquestra**, não uma camada de complexidade que o usuário precisa alimentar com vários modelos. O Grifo deve funcionar com uma única IA. Ter várias IAs é uma possibilidade, nunca um requisito.

A regra fundamental é: **cadastrar uma IA não significa iniciá-la**. Uma conexão alternativa fica apenas registrada; não ocupa RAM/VRAM, não abre processos locais, não consome tokens e não gera cobranças enquanto não for efetivamente chamada.

## Experiência do usuário

No painel de configurações do Modo Grifo:

1. **IA principal** — uma conexão cadastrada escolhida pelo usuário. É o padrão global do chat do Grifo.
2. **IAs alternativas (+)** — conexões opcionais que podem ser guardadas como candidatas para futuras decisões do orquestrador.
3. **Adicionar IA** — registra a configuração preenchida no formulário de conexão existente. A chave é enviada ao backend e armazenada no cofre local grifo-secrets.json; a API nunca a devolve.
4. **Custo/acesso** — a pessoa classifica a conexão como gratuita, paga ou não confirmada. Não inferir que custo desconhecido é gratuito.

A seleção é persistida em orchestration_settings no SQLite principal (grifo.sqlite3), separada das credenciais e das conexões. A API local é GET/PUT /api/orchestration.

## Comportamento implementado

- O chat principal consulta a seleção global.
- Se houver IA principal escolhida, ela tem precedência sobre a ordenação automática por prioridade.
- Se a IA principal selecionada estiver desabilitada, removida, sem modelo ou sem credencial válida, o Grifo informa o problema. Não troca silenciosamente para outra IA nem para a configuração antiga.
- Se nenhuma IA principal tiver sido escolhida, o comportamento legado continua disponível: o runtime tenta uma conexão elegível e, se não houver, usa grifo-config.json.
- Uma conexão remota paga pode ser usada quando o próprio usuário a seleciona explicitamente como IA principal. A seleção de uma conexão marcada como gratuita continua sujeita às regras de segurança.
- Credenciais continuam fora do SQLite e fora da resposta ao navegador.

## O que alternativas significam nesta etapa

As alternativas são **cadastradas e persistidas**, mas ainda não são convocadas automaticamente pelo runtime. O roteador por tarefa, a seleção por capacidades e a colaboração simultânea são etapas futuras.

Isso é intencional: não vamos simular uma orquestração inteligente antes de existir um mecanismo seguro para decidir quando chamar outro modelo. Até lá, a IA principal basta e nenhuma alternativa é iniciada em segundo plano.

## Paralelismo e orçamento

- Uma IA por vez é o comportamento padrão.
- Não iniciar modelos locais alternativos automaticamente.
- Não presumir que o usuário tem RAM, VRAM, CPU, largura de banda, cotas ou créditos para múltiplas chamadas.
- Colaboração paralela será opt-in e limitada por orçamento de recursos e custo.
- Antes de uma chamada alternativa futura, o orquestrador deverá avaliar benefício, capacidades, disponibilidade, custo, privacidade e recursos.
- Operações determinísticas devem continuar sendo executadas pelo Rust/ferramentas locais quando isso for mais eficiente.

## Compatibilidade e limites atuais

- A configuração antiga grifo-config.json continua válida quando não há IA principal cadastrada.
- As conexões são reutilizadas por ID; a seleção não duplica endpoints nem credenciais.
- O runtime atual só aceita endpoints HTTPS remotos e HTTP em loopback. Conexões locais que apontem para IPs de rede não-loopback ainda não são elegíveis; isso preserva a barreira de segurança existente e precisa de uma decisão/testes próprios antes de ampliar.
- O painel foi integrado ao Modo Grifo. A seleção já controla o chat principal; outros módulos ainda precisam ser migrados para consultar o mesmo contrato.
- A lista de alternativas ainda é uma lista de possibilidades, não um fallback automático nem uma execução paralela.

## Próximas etapas

1. Fazer os módulos existentes consumirem o mesmo seletor global.
2. Catalogar capacidades verificadas e saúde sem consultas contínuas ou processos residentes.
3. Convocar alternativas somente quando uma tarefa justificar e o orçamento permitir.
4. Implementar fallback classificado, preservando contexto e evitando repetir ferramentas com efeitos colaterais.
5. Adicionar colaboração simultânea opcional, com limite explícito de concorrência, custo e memória.

## Critérios de aceite permanentes

- Uma única IA é suficiente para usar o Grifo.
- Alternativas não iniciam nem consomem recursos só por estarem cadastradas.
- Nenhuma chamada paga ocorre sem escolha/permissão explícita.
- Falhas da IA principal escolhida são visíveis; não há troca silenciosa.
- O usuário pode limpar alternativas e continuar usando somente a principal.
- O orquestrador explica suas escolhas e nunca transforma quantidade de modelos em objetivo.

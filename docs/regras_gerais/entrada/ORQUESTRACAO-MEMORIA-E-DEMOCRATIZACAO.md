# Orquestração, memória e liberdade de criação — Grifo Agent 🦅

Este documento registra decisões de produto e contratos arquiteturais acordados para orientar a evolução do Grifo. **Não declara funcionalidades futuras como implementadas.** O estado real continua sendo determinado pelo código, pelos testes e pelas evidências do CI.

## 1. Missão: ampliar a capacidade com os recursos disponíveis

O Grifo deve democratizar o uso de IA. Seu funcionamento não pode pressupor que a pessoa assine vários serviços, possua uma GPU ou tenha um computador poderoso.

- Integrar modelos locais, gratuitos e pagos.
- Não obrigar o usuário a contratar um provedor específico.
- Não esconder diferenças reais de qualidade, contexto, velocidade, custo ou disponibilidade.
- Priorizar opções locais e gratuitas quando forem adequadas, sem impedir que o usuário habilite serviços pagos.
- Oferecer caminhos úteis mesmo quando só houver um modelo pequeno ou recursos limitados.
- Tratar o resultado alcançado com recursos modestos como uma conquista válida; qualidade visual ou sofisticação não deve ser confundida com o valor do trabalho realizado.

O Grifo deve informar limites e alternativas com honestidade, nunca fingir que modelos ou planos são equivalentes.

## 2. O Grifo orquestra; modelos e ferramentas colaboram

O Grifo é o orquestrador central, não apenas uma interface de chat nem uma coleção de agentes com nomes diferentes.

Para cada tarefa, deve selecionar a combinação apropriada de:
- operações determinísticas implementadas no próprio Grifo;
- ferramentas locais e offline;
- ferramentas online;
- bibliotecas, serviços e módulos de terceiros;
- modelos locais, gratuitos ou pagos, conforme a política do usuário;
- módulos especializados internos, quando houver competência real e necessidade demonstrada.

Não existe regra de rejeitar dependências externas. Cada integração deve ser avaliada por adequação funcional, segurança, licença, compatibilidade, custo, manutenção, desempenho, privacidade e qualidade da evidência produzida. Reutilizar uma boa peça existente pode ser melhor do que reimplementá-la.

Exemplos de trabalho offline que não devem consumir tokens sem necessidade: calcular hashes, ler arquivos e intervalos, enumerar diretórios, comparar diffs, consultar Git local, validar JSON, executar testes e persistir resultados.

Modelos devem concentrar-se em interpretação, raciocínio, planejamento, síntese e resolução de ambiguidades. O Grifo executa operações mecânicas de maneira determinística e retorna resultados estruturados e compactos.

A escolha da combinação deve considerar o objetivo e os recursos disponíveis, não maximizar a quantidade de modelos, agentes, chamadas ou ferramentas.

## 3. Roteamento consciente de recursos

O roteador deve considerar:
- requisitos da tarefa e capacidades efetivamente conhecidas;
- modelo, provedor, contexto e modalidades suportadas;
- custo e nível de acesso, com origem e data da informação;
- disponibilidade, latência e limites conhecidos;
- recursos locais de CPU, RAM e armazenamento;
- privacidade e necessidade de conexão externa;
- permissões e efeitos colaterais da etapa.

Valores desconhecidos não são equivalentes a gratuitos, ilimitados ou suportados. O usuário mantém controle explícito sobre o uso de serviços pagos. Fallback só pode ocorrer quando a falha for classificada e a repetição não duplicar efeitos colaterais.

## 4. Memória que acompanha a evolução real

A memória não deve ser apenas um conjunto de respostas ou resumos. Deve preservar a história verificável do projeto.

Quando o estado do projeto mudar, o Grifo deve procurar registrar, conforme as ferramentas disponíveis:
- commit, branch e diff observados;
- arquivos criados, modificados, renomeados ou removidos;
- hashes/versões e intervalos afetados;
- símbolos e funções identificados, com limitações do parser;
- relações afetadas na árvore/grafo;
- tarefas, decisões, planos, resultados e testes;
- evidências que sustentam cada afirmação.

A captura automática deve ser incremental e idempotente sempre que possível. Não deve copiar indiscriminadamente o conteúdo inteiro dos arquivos ou bancos para a memória. O conteúdo relevante é recuperado sob demanda.

### 4.1 Proveniência e classes de conhecimento

Cada registro deve distinguir, no mínimo:
- **Fato observado:** confirmado por Git, filesystem, parser, teste, ferramenta ou outra fonte identificada.
- **Interpretação de IA:** explicação ou inferência feita por um modelo.
- **Decisão humana:** escolha ou requisito declarado pelo usuário.
- **Hipótese pendente:** informação plausível ainda sem confirmação.
- **Divergência:** conclusões incompatíveis ainda não resolvidas.

Guardar a origem, autor/modelo ou ferramenta, horário, escopo, versão do projeto, evidência, confiança quando aplicável e estado de validação. Não transformar uma interpretação em fato apenas porque foi escrita no banco ou repetida por vários modelos.

A IA tem papel ativo e prioritário na construção e atualização do conhecimento interpretativo. Isso não substitui evidências para fatos verificáveis nem apaga decisões humanas.

### 4.2 Divergências

Consenso entre modelos não é prova de verdade. Quando modelos discordarem:
1. preservar as conclusões e suas proveniências;
2. comparar evidências;
3. usar verificações determinísticas sempre que possível;
4. pedir análise adicional se isso puder resolver o conflito;
5. se a divergência relevante continuar sem resolução, pedir a decisão do usuário.

O Grifo não deve escolher silenciosamente um lado nem descartar a divergência. Uma decisão humana explícita deve ser registrada como decisão, sem reescrever evidências históricas que a contradigam.

## 5. Intenção do criador e autonomia responsável

O Grifo deve ajudar a realizar o projeto que a pessoa deseja, não conduzir o projeto para uma direção que o usuário nunca escolheu.

- Requisitos, objetivos, restrições e decisões humanas precisam ser recuperáveis antes de tarefas relacionadas.
- O agente pode agir autonomamente quando o objetivo e os limites estiverem claros.
- Diante de ambiguidade relevante ou divergência não resolvida, deve interromper a parte dependente e pedir a decisão do usuário.
- Pode continuar trabalho independente que não dependa daquela decisão, sem presumir a resposta.
- Mudanças de escopo, arquitetura ou comportamento que alterem a intenção do projeto exigem confirmação.
- Decisões devem ser rastreáveis, revisáveis e corrigíveis; a memória deve preservar tanto a decisão quanto seu contexto.

## 6. Composição de módulos e dependências

O Grifo deve ser capaz de combinar peças diferentes. Uma biblioteca externa, um utilitário do sistema, um serviço remoto ou um módulo próprio podem ser a melhor solução em contextos diferentes.

Antes de integrar uma peça, avaliar:
- problema concreto que ela resolve;
- contrato, maturidade e manutenção;
- licença e possibilidade de distribuição;
- segurança, permissões e superfície de ataque;
- compatibilidade com o ambiente e os modelos;
- custo de execução, rede, tokens e memória;
- como testar, substituir ou desativar a integração;
- quais dados são enviados a terceiros.

A integração deve ter limites claros, resultados estruturados e registro de proveniência. Não se deve adotar ou rejeitar uma dependência apenas por ser externa.

## 7. Implementação em etapas e critérios de aceite

Estas decisões orientam entregas incrementais. Não é correto declarar o orquestrador completo antes de haver módulos, contratos, testes e evidências.

1. **Fundação de segurança e consistência:** caminhos de dados centralizados, indexação segura, exclusões coerentes, migrações e testes de integração.
2. **Proveniência e histórico:** registrar eventos de mudança, versões, fatos observados, interpretações e decisões sem sobrescrever a história.
3. **Intenção e conflitos:** persistir requisitos/decisões e implementar estados de divergência, evidências e solicitação de decisão humana.
4. **Orquestração de ferramentas:** catálogo de capacidades, permissões, custos, efeitos colaterais e execução local/online com escolha explicável.
5. **Roteamento de modelos:** seleção por tarefa e recursos; custos/cotas/saúde com dados confiáveis; fallback seguro e preservação de sessão.
6. **Composição de módulos:** descoberta/registro controlado de ferramentas e bibliotecas, avaliação de compatibilidade e testes de integração.
7. **Especialização real:** módulos de análise, implementação e QA somente quando cada um possuir processos, ferramentas, limites e resultados verificáveis.

Critérios permanentes:
- não afirmar implementação sem código e evidência;
- não afirmar validação sem executar testes adequados;
- preservar dados e compatibilidade;
- não repetir automaticamente operações com efeitos colaterais;
- mostrar por que uma ferramenta/modelo foi escolhido;
- informar quando não houver opção gratuita ou local adequada;
- pedir a decisão humana quando a intenção estiver em risco.

## 8. Relação com DataRabbit e SQLite

O uso de SQLite no núcleo relacional do Grifo não invalida DataRabbit. São ferramentas para necessidades diferentes. O DataRabbit em C e Rust pode continuar útil quando um projeto precisa de armazenamento extremamente simples; SQLite é mais adequado às relações, consultas e transações exigidas pela memória do Grifo.

A regra é escolher a peça que melhor atende ao problema concreto, não declarar uma tecnologia vencedora para todos os cenários.

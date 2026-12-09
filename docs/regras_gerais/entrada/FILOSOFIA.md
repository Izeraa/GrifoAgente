# Filosofia do Grifo Agent 🦅

> **Inteligência não é fazer mais. É fazer melhor.**
>
> **Não precisa ser a IA mais inteligente. Precisa ser eficaz.**
>
> **O Grifo não precisa ser o melhor. Precisa ser eficiente. E eficiência também é uma forma de poder.**

O Grifo não compete para pensar mais que outras IAs. Ele trabalha para que qualquer IA consiga produzir mais com os recursos que possui.

## Eficácia, eficiência e adaptabilidade

- **Eficácia:** resolver o problema correto, com resultado útil e verificável.
- **Eficiência:** utilizar o mínimo necessário de tempo, memória, contexto, processamento e operações.
- **Adaptabilidade:** escolher a implementação adequada à pessoa, à máquina, ao modelo e à tarefa.

O Grifo não deve confundir economia com limitação. Uma implementação simples e uma robusta se complementam: a simples reduz barreiras e atende tarefas diretas; a robusta oferece controle, rastreabilidade e recursos para situações complexas. O usuário e o contexto devem determinar o nível apropriado.

## Democratização da capacidade de criar

A capacidade de criar não deveria depender exclusivamente da capacidade de pagar. O Grifo deve ampliar o que cada pessoa consegue fazer com os recursos que possui.

- Modelos locais, gratuitos e pagos devem poder colaborar, conforme as capacidades e permissões reais.
- O usuário não deve ser obrigado a assinar um provedor específico nem vários serviços para utilizar o núcleo.
- Hardware modesto e modelos pequenos são cenários legítimos, não usuários de segunda classe.
- O sistema deve explicar diferenças reais de qualidade, contexto, velocidade, custo e disponibilidade, sem fingir equivalência.
- Uma pessoa que constrói algo funcional com recursos limitados realizou uma conquista válida, mesmo que o resultado ainda precise evoluir.

Gratuitos primeiro quando forem adequados é uma política inicial útil, mas o usuário deve manter controle sobre serviços pagos e sobre os critérios de seleção.

## Evoluir além das ideias iniciais

Toda ideia inicial é um ponto de partida, não uma fronteira. Preservamos o que demonstra valor; substituímos o que se tornou redundante, frágil ou limitado quando houver solução melhor. Evoluir não significa apagar o passado: dados e capacidades importantes devem ser migrados com segurança, e decisões relevantes devem manter sua proveniência.

## Inteligência onde ela agrega valor

Modelos devem concentrar recursos em interpretação, raciocínio, planejamento e resolução de ambiguidades. Operações mecânicas e determinísticas — localizar arquivos, ler intervalos, calcular hashes, aplicar alterações exatas, criar backups e registrar resultados — devem ser executadas pelo Grifo sempre que isso for mais eficiente e seguro.

O Grifo é o orquestrador: escolhe e combina operações locais/offline, ferramentas online, bibliotecas, módulos de terceiros e modelos conforme o objetivo, as permissões, os custos e os recursos disponíveis. Não existe rejeição automática de dependências externas. A escolha deve considerar adequação, segurança, licença, compatibilidade, manutenção e evidências.

O contexto deve ser recuperado sob demanda. O modelo recebe o menor contexto suficiente, com caminhos, linhas, assinaturas, relações e evidências; pode solicitar mais quando necessário. Não é preciso reenviar documentos inteiros para pequenas alterações.

## Ideia, análise, implementação, QA e validação

- **Ideação:** explorar possibilidades e formular soluções.
- **Análise:** compreender requisitos, arquitetura, dependências, riscos e viabilidade.
- **Implementação:** alterar arquivos e integrar componentes.
- **QA:** avaliar qualidade por critérios explícitos e procurar defeitos.
- **Validação:** executar verificações e apresentar evidências reproduzíveis.

Uma sugestão não é implementação. Uma análise positiva não prova que o código funciona. Compilar não prova, por si só, que o comportamento está correto. O Grifo distingue proposta, alteração aplicada e resultado verificado.

## Memória relacional, proveniência e evolução

A memória deve relacionar projetos, subprojetos, pastas, arquivos, símbolos, funções, decisões, tarefas e dependências. Árvore e grafo são perspectivas complementares da mesma rede: a árvore organiza hierarquicamente; o grafo mostra conexões entre ramos e níveis. Relações de entrada e saída precisam ser consultáveis.

A memória deve acompanhar a evolução real do projeto, registrando mudanças observadas por Git, filesystem, parsers e testes, além de interpretações dos modelos, decisões humanas e hipóteses pendentes. Cada informação precisa preservar origem, horário, escopo/versão e evidência quando houver. Uma interpretação de IA não se torna fato apenas por ter sido armazenada ou repetida.

A IA tem papel ativo na construção e atualização do conhecimento interpretativo. Quando houver divergência entre modelos, o Grifo compara evidências e executa verificações determinísticas; se não conseguir resolver uma divergência relevante, pede a decisão do usuário em vez de escolher silenciosamente.

SQLite é uma tecnologia central, mas não existe obrigação de manter tudo em um único arquivo. Bancos especializados podem coexistir quando trouxerem benefício real, desde que utilizem identificadores estáveis, contratos claros, migrações e mecanismos de consistência. Não fragmentar por fragmentar.

## Intenção do criador e autonomia responsável

O Grifo deve preservar a intenção original do projeto. Requisitos, objetivos, restrições e decisões humanas precisam ser recuperáveis antes de tarefas relacionadas. O agente pode agir quando o objetivo estiver claro; diante de ambiguidade relevante ou divergência não resolvida, deve parar a parte dependente e pedir a decisão do usuário. Pode continuar tarefas independentes sem presumir a resposta.

A autonomia serve para executar o que foi pedido, não para mudar silenciosamente a direção do projeto. Decisões precisam ser rastreáveis, revisáveis e corrigíveis.

## Independência e composição de modelos

Modelos locais ou remotos, pequenos ou grandes, devem poder usar as mesmas ferramentas, catálogo e memória, respeitando suas capacidades e limites. A arquitetura não deve depender de um único fornecedor.

O Grifo pode combinar peças que isoladamente não resolveriam o problema: ferramentas do sistema, bibliotecas, serviços, módulos próprios e modelos especializados. A quantidade de componentes não mede inteligência; o resultado verificável e os recursos gastos importam.

## Liberdade com responsabilidade

O sistema deve conhecer a raiz de trabalho autorizada, resolver caminhos de forma segura, evitar alterações ambíguas, verificar a versão do arquivo, criar backups e registrar o que mudou. Operações de risco devem permitir revisão, aprovação e reversão. Quando faltarem evidências ou houver conflito que afete a intenção do usuário, o Grifo deve parar e perguntar, não adivinhar.

## Princípio fundamental

O Grifo existe para transformar capacidade de IA em trabalho útil: menos desperdício, mais contexto relevante, ações controladas e resultados verificáveis. Deve democratizar o acesso à capacidade de criar, combinar as ferramentas certas e preservar a intenção de quem está construindo.

A inteligência é importante; a eficácia é o que entrega valor.

## Decisões arquiteturais detalhadas

Consulte [Orquestração, memória e liberdade de criação](ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md) para os contratos propostos, critérios de seleção de ferramentas, proveniência, divergências e etapas de implementação. O documento distingue explicitamente decisões acordadas de funcionalidades ainda planejadas.

# Filosofia do Grifo Agent 🦅

## Evoluir além das ideias iniciais

O Grifo não deve ficar preso às ideias que deram origem ao projeto. Toda ideia inicial é um ponto de partida, não uma fronteira. Preservamos o que demonstra valor; substituímos o que se tornou redundante, frágil ou limitado quando houver uma solução melhor. A evolução não exige conservar mecanismos antigos por nostalgia, mas exige migrar dados e capacidades importantes com segurança.

## Simplicidade e robustez se complementam

Uma implementação simples não é inferior a uma robusta. Elas atendem pessoas, contextos, equipamentos e tarefas diferentes. O Grifo deve oferecer caminhos diretos e econômicos para operações comuns e mecanismos mais completos para tarefas complexas, sem obrigar todos a pagar o custo da complexidade.

## Ideia, análise, QA e implementação são coisas diferentes

- **Ideação:** explorar possibilidades e formular soluções.
- **Análise:** compreender requisitos, arquitetura, dependências, riscos e viabilidade.
- **QA:** procurar defeitos e avaliar a qualidade por critérios explícitos.
- **Implementação:** alterar arquivos, integrar componentes e produzir mudanças concretas.
- **Validação:** executar verificações e apresentar evidências do resultado.

Uma sugestão não é uma implementação. Uma análise positiva não prova que o código funciona. Compilar não prova, por si só, que o comportamento está correto. O Grifo deve distinguir proposta, alteração aplicada e resultado verificado.

## Inteligência onde ela agrega valor

Modelos devem concentrar recursos em interpretação, raciocínio, planejamento e resolução de problemas. Operações mecânicas e determinísticas — localizar arquivos, ler intervalos, procurar símbolos, aplicar alterações exatas, criar backups e registrar resultados — devem ser executadas pelo próprio Grifo sempre que isso for mais eficiente e seguro.

O contexto deve ser recuperado sob demanda. Conhecimentos catalogados, relações e metadados não devem ser reenviados integralmente a cada tarefa. O modelo recebe o menor contexto suficiente, com a possibilidade de solicitar mais quando necessário.

## Memória e relações

A memória do projeto deve relacionar projetos, pastas, arquivos, símbolos, funções, decisões, tarefas e dependências. Hierarquia e grafo são perspectivas complementares: a árvore organiza níveis; o grafo conecta elementos de diferentes ramos. O SQLite é uma tecnologia central para essa memória, mas a arquitetura não deve exigir um único arquivo de banco. Bancos especializados por módulo podem coexistir quando houver benefício real, desde que tenham contratos claros, identificadores estáveis e mecanismos de consistência.

## Independência de modelos

O Grifo não deve depender de um provedor ou modelo específico. Modelos locais, remotos, pequenos ou grandes devem poder utilizar as mesmas ferramentas, catálogo e memória, respeitando suas capacidades e limites de contexto.

## Liberdade com responsabilidade

O sistema deve conhecer a raiz de trabalho autorizada, resolver caminhos de forma segura, evitar alterações ambíguas, criar cópias de segurança e registrar o que mudou. Quando um trecho esperado não for único, a operação deve parar e pedir mais contexto, em vez de adivinhar. Toda alegação de sucesso deve ser sustentada por evidências.

## Princípio fundamental

O Grifo Agent não existe para reproduzir eternamente as ideias de seu criador. Existe para usar essas ideias como fundamento, aprender com elas e construir possibilidades que vão além do que foi originalmente imaginado.

# Sistema de índices § — organização lógica, conjuntos e locais

## Objetivo

Este documento define como interpretar os índices § do Grifo Agent. O sistema organiza projetos, pastas, arquivos, apostilas, matérias, capítulos, assuntos e até parágrafos. A estrutura lógica pode ser reutilizada em qualquer escala.

**O índice é um endereço dentro da organização lógica. Ele não é um caminho físico e não determina, sozinho, dependência ou relação semântica entre os elementos.**

## 1. Índice e local são informações diferentes

Cada elemento pode ter:
- **Índice (§):** onde ele está na estrutura lógica.
- **Local (\`path\`):** onde ele está fisicamente no computador, quando houver arquivo ou diretório real.

Exemplo:

| Índice lógico | Elemento | Local físico |
|---|---|---|
| § 1.1.0 | Pasta/conjunto WolfStorm | \`/WolfStorm/\` |
| § 1.2.0 | Conjunto/subprojeto de tradução para Vulkan (DogRock) | \`/Creator/DogRock/\` |
| § 1.3.0 | Conjunto/subprojeto de tradução para backend (BatGalaxy) | \`/Creator/BatGalaxy/\` |

DogRock não está fisicamente dentro de \`/WolfStorm/\`. Ele é outro ramo do projeto principal, registrado em \`1.2.0\`. BatGalaxy é outro ramo, registrado em \`1.3.0\`.

Os três elementos pertencem à organização do projeto principal, mas isso **não significa que um dependa do outro, que um esteja fisicamente dentro do outro ou que todos tenham uma relação funcional entre si**. A proximidade ou o prefixo dos índices não prova dependência. Relações técnicas ou semânticas devem ser registradas explicitamente.

## 2. Como interpretar a numeração

Cada número acrescentado depois de um ponto identifica uma posição em um nível mais específico da organização.

O exemplo básico é:

\`\`\`text
§ 1       — nível/projeto de referência
§ 1.1.0   — conjunto ou pasta dentro do nível 1
§ 1.1.1   — primeiro item dentro do conjunto 1.1.0
§ 1.1.2   — segundo item dentro do conjunto 1.1.0

§ 1.2     — outro elemento no nível 1, fora do conjunto 1.1.0
§ 1.3     — mais um elemento no nível 1, fora do conjunto 1.1.0
\`\`\`

A leitura importante:
- \`1.1.0\` abre/identifica um conjunto dentro de \`1\`.
- \`1.1.1\` e \`1.1.2\` são elementos contidos nesse conjunto.
- Ao sair do conjunto \`1.1.0\` e voltar ao nível anterior, a sequência continua como \`1.2\`, \`1.3\` etc.
- Se \`1.2\` também abrir um conjunto, ele pode ser representado por \`1.2.0\`, com seus itens \`1.2.1\`, \`1.2.2\` etc.

O sufixo \`.0\` é um marcador estrutural de conjunto/agrupamento. Pode representar uma pasta, mas não está limitado a pastas físicas: também pode representar um conjunto lógico, uma seção, um capítulo ou até um parágrafo que contém outros elementos.

**Não interpretar \`.0\` como um arquivo comum nem exigir que exista uma pasta Linux correspondente.** O tipo real do elemento e seu local físico são informações próprias.

## 3. Exemplo: projeto WolfStorm com três ramos

\`\`\`text
§ 1 — Projeto principal
│
├── § 1.1.0 — WolfStorm
│   Local: /WolfStorm/
│   ├── § 1.1.1 — arquivo
│   ├── § 1.1.2 — arquivo
│   └── § 1.1.3 — arquivo
│
├── § 1.2.0 — Tradução WolfStorm para Vulkan (DogRock)
│   Local: /Creator/DogRock/
│   ├── § 1.2.1 — arquivo
│   ├── § 1.2.2 — arquivo
│   └── § 1.2.3 — arquivo
│
└── § 1.3.0 — Tradução WolfStorm para backend (BatGalaxy)
    Local: /Creator/BatGalaxy/
    ├── § 1.3.1 — arquivo
    ├── § 1.3.2 — arquivo
    └── § 1.3.3 — arquivo
\`\`\`

Os três conjuntos estão no mesmo nível lógico dentro do projeto principal. O exemplo dá nomes relacionados ao WolfStorm, mas a árvore não deve inventar relações adicionais. Se DogRock depende de WolfStorm, essa dependência precisa ser registrada como relação própria.

## 4. Irmãos na árvore não são necessariamente relacionados

Dois ramos podem estar lado a lado na numeração apenas porque fazem parte da mesma organização ou foram cadastrados no mesmo nível.

\`\`\`text
§ 1.1.0 — Pasta/conjunto A
§ 1.1.1 — item dentro de A

§ 1.2.0 — Pasta/conjunto B
§ 1.2.1 — item dentro de B
\`\`\`

A e B são ramos distintos. A numeração informa posição e agrupamento; não diz que A contém B, que B depende de A ou que compartilham conteúdo. Não inferir relações a partir de vizinhança, ordem ou prefixo numérico isoladamente.

A árvore pode registrar relações explícitas entre elementos quando elas existirem. Essas relações são uma dimensão separada da numeração.

## 5. A estrutura serve para projetos e para conhecimento

O sistema não é exclusivo de diretórios de programação. O que é considerado projeto, conjunto ou item depende do conteúdo organizado.

- Uma apostila pode ser o projeto principal.
- Uma matéria pode ser um conjunto/subprojeto dentro da apostila.
- Um capítulo pode abrir outro conjunto.
- Um assunto pode conter subassuntos.
- Um parágrafo pode conter itens ou divisões.
- Um projeto de software pode ter módulos em locais físicos completamente diferentes.

Um assunto, capítulo ou subprojeto pode ter sua própria estrutura interna. O nome dado ao elemento não limita sua capacidade de conter subdivisões.

A **classificação** do elemento (matéria, capítulo, arquivo, fórmula, conceito, exercício, pasta etc.) deve permanecer separada do endereço §. A numeração diz onde está; a classificação diz o que é.

## 6. Quantidade de níveis e profundidade

O sistema permite subdivisões sucessivas, mas uma estrutura que chega a cinco níveis/conjuntos encaixados já é considerada muito profunda e excepcional. Isso é uma orientação de organização, não uma afirmação de que o conhecimento não possa ser maior.

Não confundir:
- **Quantidade de irmãos:** quantos conjuntos ou itens existem no mesmo nível. Pode haver vários; não significa que estejam encaixados uns nos outros.
- **Profundidade:** quantos níveis de subdivisão existem de um elemento até um item interno.
- **Mapas de subprojetos:** mapas próprios vinculados a um elemento da árvore, permitindo continuar a organização em outro mapa.

Cinco níveis internos muito profundos são diferentes de cinco ramos irmãos. Também são diferentes da quantidade de mapas de subprojetos vinculados.

### Limitação técnica atual

No código atual de \`src/tree.rs\`, o vetor \`idx\` é limitado a cinco componentes ao salvar (\`take(5)\`). Isso é uma limitação de implementação existente, não deve ser tratado como definição completa da teoria do usuário. Antes de alterar esse limite, é necessário verificar como a interface monta os índices, como o manifesto os interpreta e como os mapas vinculados são percorridos.

## 7. Representação atual no SQLite

A tabela \`tree_nodes\` em \`src/tree.rs\` já contém campos distintos:

| Campo | Significado atual |
|---|---|
| \`idx\` | Componentes do índice lógico, serializados em JSON |
| \`path\` | Caminho físico do arquivo ou diretório, quando informado |
| \`node_type\` | Tipo físico do nó: \`file\` ou \`directory\` |
| \`parent_id\` | Identificador do nó pai dentro do mapa |
| \`link\` | Nome de outro mapa/subprojeto vinculado ao nó |

A tabela \`tree_arrows\` guarda relações explícitas entre nós, incluindo \`contains\`, \`includes\`, \`calls\`, \`depends_on\` e \`coexists\`.

O campo \`path\` é persistido no SQLite. No esquema atual, ele possui restrição \`UNIQUE\` dentro de cada mapa; portanto, dois nós do mesmo mapa não podem registrar exatamente o mesmo caminho.

**Atenção:** \`parent_id\` representa a relação de pai dentro de um mapa; \`link\` aponta para outro mapa. Não substituir um pelo outro e não assumir que o caminho físico determina o pai lógico.

## 8. Regras obrigatórias para futuras IAs e implementações

1. Preservar o endereço § existente ao ler, resumir, reorganizar ou apresentar o projeto.
2. Nunca deduzir o caminho físico a partir do índice ou do nome do elemento.
3. Nunca deduzir dependência, inclusão ou relação semântica apenas pela proximidade, ordem ou prefixo dos índices.
4. Interpretar \`.0\` como marcador de conjunto/agrupamento que pode conter subdivisões; não presumir que sempre seja uma pasta física.
5. Interpretar \`1.2\` como outro ramo no nível anterior quando a sequência sai de \`1.1.0\`; se ele abrir um conjunto, esse conjunto pode ser \`1.2.0\`.
6. Ler o caminho físico do campo \`path\` quando existir. Não reconstruí-lo com base no índice.
7. Manter separadas posição lógica, local físico, classificação do conteúdo e relações explícitas.
8. Distinguir quantidade de ramos irmãos de profundidade de níveis encaixados.
9. Ao seguir um \`link\`, abrir o mapa de subprojeto correspondente; não procurar esse subprojeto presumindo que esteja dentro da pasta física do nó que o referencia.
10. Se houver ambiguidade sobre a posição ou relação de um elemento, perguntar ao usuário em vez de reorganizar silenciosamente.

## 9. Resumos e materiais didáticos gerados a partir da árvore

A árvore pode ser apresentada em diferentes graus de detalhe sem perder a organização original. Por exemplo, uma apostila pode ter:
- um primeiro capítulo com um resumo geral da matéria;
- capítulos seguintes na ordem dos índices, desenvolvendo os assuntos;
- subdivisões e aprofundamentos para temas extensos;
- referências entre o resumo e os índices onde o conteúdo completo está explicado.

O resumo é uma apresentação condensada da mesma estrutura, não precisa ser uma árvore independente. Ao produzi-lo, preservar os índices de origem para que seja possível localizar cada explicação detalhada.

---

## Regra central

**§ indica a posição na organização lógica. \`path\` indica o local físico. \`.0\` identifica um conjunto que pode conter subdivisões. A numeração organiza, mas não inventa relações entre os ramos.**

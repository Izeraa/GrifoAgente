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

A arquitetura aceita até cinco componentes numéricos por código §. Dois ou três níveis devem bastar para a maioria dos projetos; quatro e cinco ficam disponíveis para casos excepcionais. Não existe obrigação de preencher todos os níveis.

Não confundir:
- **Quantidade de irmãos:** quantas divisões existem no mesmo nível. Pode crescer sem transformar-se em profundidade.
- **Profundidade do índice:** quantos componentes numéricos formam o endereço lógico.
- **Profundidade da árvore visual:** quantos níveis de nós estão encaixados no mapa.
- **Quantidade de mapas vinculados:** quantos mapas de subprojetos estão conectados.

Essas medidas são independentes. Uma árvore visual pode ser profunda sem que cada nó precise de um índice profundo; vários sistemas podem ser irmãos lógicos sem depender uns dos outros.

### Regra operacional

O catálogo lógico valida códigos com um a cinco componentes numéricos. Os cinco campos SVG são opcionais e manuais. O botão Registrar § sincroniza os códigos preenchidos; não calcula índices pela hierarquia visual.

A varredura de pastas constrói nós e relações de contenção para a Árvore, mas não cria índices lógicos a partir da profundidade dos diretórios. O limite de cinco é uma capacidade operacional inicial, não a definição conceitual do sistema.

## 7. Representação no SQLite

O catálogo lógico é persistido no banco principal `GrifoAgente/grifo.sqlite3`:

| Tabela | Responsabilidade |
|---|---|
| `logical_indices` | Identidade do projeto, código §, nome, classificação e descrição |
| `logical_index_nodes` | Associação entre índice, mapa visual, nó e caminho físico |
| `logical_index_relations` | Relações explícitas entre índices |

Um índice pode estar associado a vários nós/arquivos. Também pode existir sem mapa visual. A sincronização de um mapa atualiza apenas suas associações, sem apagar a identidade dos índices.

Os mapas visuais continuam em bancos próprios dentro de `GrifoAgente/trees/`. Neles, `tree_nodes` mantém a geometria, a hierarquia local, o caminho físico, as funções e os cinco campos § editáveis que aparecem no SVG. Esses campos são a representação editável do código no mapa; o catálogo central é a referência compartilhada para pesquisa.

| Campo de `tree_nodes` | Significado |
|---|---|
| `idx` | Componentes do índice lógico exibido/editado no nó; opcional |
| `path` | Caminho físico registrado para o arquivo ou diretório |
| `node_type` | Tipo físico do nó: `file` ou `directory` |
| `parent_id` | Pai na hierarquia visual deste mapa |
| `link` | Nome de outro mapa/subprojeto vinculado ao nó |

A tabela `tree_arrows` guarda relações explícitas entre nós, incluindo `contains`, `includes`, `calls`, `depends_on` e `coexists`. A tabela `logical_index_relations` registra relações entre divisões lógicas; são relações diferentes das setas visuais.

O campo `path` não é calculado a partir do índice. No esquema atual, ele possui restrição `UNIQUE` dentro de cada mapa; portanto, dois nós do mesmo mapa não podem registrar exatamente o mesmo caminho.

**Atenção:** `parent_id` representa a hierarquia dentro de um mapa; `link` aponta para outro mapa; o índice § identifica uma divisão lógica. Não substituir um pelo outro.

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



## 10. Separação arquitetural: índice lógico e Tree Builder

A finalidade principal do índice § no Grifo é identificar divisões lógicas de um projeto — por exemplo, WolfStorm DSL, DogRock, FoxHat e Hamster — para que o agente encontre a divisão certa e depois consulte seus arquivos e funções. O índice não foi criado para impor a estrutura de diretórios. A Árvore continua sendo uma funcionalidade importante para visualizar hierarquias e conexões, mas não é pré-requisito para a existência nem para a consulta dos índices.

O Grifo mantém modelos independentes:

| Modelo | Responsabilidade |
|---|---|
| Catálogo de índices lógicos | Identificar projetos, sistemas e subsistemas; permitir busca por § |
| Tree Builder | Construir e visualizar hierarquias, mapas e conexões |
| SQLite | Persistir índices, caminhos associados, funções, relações e proveniência |
| Sistema de arquivos | Manter os arquivos nos locais físicos escolhidos |

### Catálogo lógico no SQLite principal

O catálogo é persistido em GrifoAgente/grifo.sqlite3:

- logical_indices: identidade do projeto, código §, nome, classificação e descrição.
- logical_index_nodes: associa um índice a nós de mapas visuais.
- logical_index_files: associa caminhos físicos diretamente aos índices, mesmo sem mapa visual; também registra quando a associação veio de um mapa.
- logical_index_relations: relações explícitas entre índices.

Um índice pode existir sem estar ligado a um mapa visual. Um nó da Árvore pode existir sem índice. Vários arquivos/nós podem compartilhar o mesmo índice lógico. O caminho físico é guardado como associação própria; nunca é calculado a partir do código §.

O identificador de projeto usado pelo catálogo é a raiz do workspace configurado no Grifo. Assim, o Context Builder consegue consultar os índices do mesmo workspace ao preparar uma tarefa para a IA.

### Profundidade operacional

O catálogo aceita de um a cinco componentes numéricos (1, 1.2, 1.2.0, 1.2.1.1.1). A profundidade 2 ou 3 deve atender à maioria dos projetos. Quatro e cinco ficam disponíveis para casos excepcionais. Não há limite equivalente para a quantidade de divisões irmãs.

A profundidade máxima é uma capacidade operacional inicial, não uma regra que obrigue cada projeto a preencher cinco níveis. O código não deduz dependências a partir de prefixos ou da proximidade dos índices.

### Árvore e SVG

A hierarquia visual continua sendo construída por parent_id e pelas relações registradas no mapa. A visão de grafo continua usando as setas explícitas. A numeração § deixou de ser calculada automaticamente a partir das setas contains ou da profundidade física das pastas.

Os cinco campos presentes no desenho são opcionais e manuais. O botão Registrar § sincroniza os códigos preenchidos com o catálogo central. A varredura de diretórios cria nós e relações visuais, mas não inventa índices lógicos a partir dos caminhos.

O layout dos campos SVG pode futuramente ser reorganizado em duas ou três filas sem alterar o formato dos índices ou o banco. Isso é apenas apresentação: não muda o modelo de dados.

### Consulta pela IA

O Context Builder consulta o catálogo lógico pelo workspace e inclui os resultados relacionados ao objetivo da tarefa. O prompt da Árvore também pode apresentar o manifesto do catálogo. A IA recebe o endereço lógico e os caminhos associados como informações separadas.

### API

- GET /api/indices?project=...: lista o catálogo de um projeto.
- GET /api/indices/{id}: consulta um índice, seus nós/caminhos associados e suas relações.
- GET /api/indices/manifest?project=...: gera um manifesto textual.
- PUT /api/indices/maps/{tree_name}: sincroniza as associações de um mapa sem apagar índices lógicos independentes.
- POST /api/indices/relations: registra uma relação explícita entre dois índices.
- DELETE /api/indices/relations/{id}: remove uma relação.
- DELETE /api/indices/{id}: remove um índice e suas associações.

Relações aceitas: contains, includes, calls, depends_on e coexists.

### Exemplo WolfStorm

- § 1 — WolfStorm (projeto)
- § 1.1 — WolfStorm DSL
- § 1.2 — DogRock
- § 1.3 — FoxHat
- § 1.4 — Hamster

O SQLite associa cada divisão aos arquivos e funções reais, mesmo que DogRock esteja em /Creator/DogRock/ e WolfStorm DSL esteja em outro diretório. Se DogRock depende da DSL, essa relação é registrada explicitamente; o número 1.2 não cria essa dependência.

## Regra central

**§ indica a posição na organização lógica. \`path\` indica o local físico. \`.0\` identifica um conjunto que pode conter subdivisões. A numeração organiza, mas não inventa relações entre os ramos.**

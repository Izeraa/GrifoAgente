# Índices §, conjuntos e subprojetos

## Objetivo

Este documento registra a semântica dos índices usada pelo Grifo Agent. O índice é um endereço lógico dentro de uma árvore de conhecimento/projeto. Ele não deve ser confundido com o caminho físico de um arquivo no computador.

A estrutura pode organizar tanto um projeto de software quanto uma apostila, uma matéria, um capítulo, um assunto ou um conjunto de parágrafos. O tipo de conteúdo é uma classificação separada da posição hierárquica.

## 1. Princípio: índice lógico não é caminho físico

Cada nó pode ter duas informações independentes:

- **Índice (§):** posição do nó na organização lógica.
- **Local (\`path\`):** caminho físico do arquivo ou diretório, quando existir.

Exemplo:

| Índice | Significado | Local físico |
|---|---|---|
| § 1.1.0 | Subprojeto WolfStorm | \`/WolfStorm/\` |
| § 1.2.0 | Tradução WolfStorm para Vulkan (DogRock) | \`/Creator/DogRock/\` |
| § 1.3.0 | Tradução WolfStorm para backend (BatGalaxy) | \`/Creator/BatGalaxy/\` |

DogRock e BatGalaxy são elementos irmãos na árvore lógica do projeto principal. Isso não significa que estejam fisicamente dentro da pasta WolfStorm. A numeração não cria, por si só, dependência técnica ou relação semântica entre eles.

As relações entre nós devem ser representadas explicitamente pelas relações/setas da árvore, e não inferidas apenas porque os índices são próximos.

## 2. Como ler os segmentos

Os números separados por ponto representam posições sucessivas na hierarquia lógica.

- \`§ 1\`: elemento ou projeto de nível principal.
- \`§ 1.1\`: primeira subdivisão direta desse elemento.
- \`§ 1.1.0\`: entrada de conjunto que abre uma subdivisão.
- \`§ 1.1.1\`, \`§ 1.1.2\`: itens pertencentes ao conjunto aberto por \`§ 1.1.0\`.
- \`§ 1.2\`, \`§ 1.3\`: outras entradas no nível anterior, depois de sair do conjunto \`1.1.0\`.

O sufixo \`.0\` marca uma entrada de conjunto/agrupamento. É uma convenção estrutural, não uma afirmação de que sempre existe uma pasta física. Dependendo do conteúdo, o conjunto pode corresponder a:

- uma pasta com arquivos;
- um grupo lógico de elementos;
- uma seção ou capítulo;
- um parágrafo que contém subdivisões;
- outro agrupamento adequado ao projeto.

Quando o conjunto representa uma pasta real, seu caminho físico deve ser registrado no campo de local.

## 3. Exemplo completo: projeto WolfStorm

O exemplo abaixo descreve uma árvore lógica com três subprojetos no segundo índice:

\`\`\`text
§ 1 — Projeto principal
│
├── § 1.1.0 — WolfStorm
│   Local: /WolfStorm/
│   ├── § 1.1.1 — arquivo
│   ├── § 1.1.2 — arquivo
│   └── § 1.1.3 — arquivo
│
├── § 1.2.0 — Tradução WolfStorm para Vulkan
│   Local: /Creator/DogRock/
│   ├── § 1.2.1 — arquivo
│   ├── § 1.2.2 — arquivo
│   └── § 1.2.3 — arquivo
│
└── § 1.3.0 — Tradução WolfStorm para backend
    Local: /Creator/BatGalaxy/
    ├── § 1.3.1 — arquivo
    ├── § 1.3.2 — arquivo
    └── § 1.3.3 — arquivo
\`\`\`

A posição de DogRock como \`1.2.0\` não o coloca dentro de \`/WolfStorm/\`. O índice expressa a organização do projeto; o campo \`path\` registra onde os arquivos realmente estão.

## 4. A árvore é reutilizável em qualquer escala

A estrutura não é exclusiva de projetos de programação. Qualquer elemento que possa ser dividido pode receber uma árvore própria.

Exemplos:

- Uma apostila pode ser o projeto principal.
- Uma matéria pode ser um subprojeto da apostila.
- Um capítulo pode ser um subprojeto da matéria.
- Um assunto pode ter subdivisões e se tornar uma árvore própria.
- Um conjunto de parágrafos pode usar a convenção \`.0\` para abrir seus itens.

A classificação do elemento (matéria, capítulo, arquivo, fórmula, conceito, exercício etc.) deve ser armazenada separadamente do endereço §.

## 5. Profundidade e subprojetos

Cinco componentes de índice são considerados um limite prático de profundidade dentro de um mesmo mapa. Chegar a cinco subdivisões sucessivas já indica uma estrutura muito profunda e deve ser tratado como algo excepcional, não como uma obrigação.

Quando uma parte do projeto crescer demais, ela pode ser representada por um mapa de subprojeto próprio e vinculada ao mapa superior. Assim, a organização pode continuar crescendo sem transformar um único índice em uma sequência interminável de segmentos.

É importante distinguir:

- **Profundidade do índice:** quantidade de segmentos do endereço § dentro de um mapa.
- **Profundidade de mapas vinculados:** quantidade de níveis de subprojetos conectados entre si.

O limite atual de cinco componentes no campo \`idx\` é uma regra presente no código de gravação de \`src/tree.rs\`. A navegação recursiva entre mapas também possui seus próprios limites operacionais; não se deve confundir esses limites com uma proibição conceitual de criar projetos maiores.

## 6. Como isso é armazenado no SQLite atualmente

A tabela \`tree_nodes\` em \`src/tree.rs\` já mantém campos que representam partes diferentes dessa estrutura:

| Campo | Função |
|---|---|
| \`idx\` | Componentes do índice lógico, serializados como JSON |
| \`path\` | Local físico do arquivo ou diretório, quando informado |
| \`node_type\` | Distingue \`file\` e \`directory\` |
| \`parent_id\` | Identifica o nó pai na hierarquia do mapa |
| \`link\` | Nome de outro mapa/subprojeto vinculado ao nó |

A tabela \`tree_arrows\` registra relações explícitas entre nós, como \`contains\`, \`includes\`, \`calls\`, \`depends_on\` e \`coexists\`.

O campo \`path\` já existe e é persistido no SQLite. No esquema atual, ele também possui restrição \`UNIQUE\` dentro de cada mapa: dois nós do mesmo mapa não podem registrar o mesmo caminho.

## 7. Regras para futuras IAs e implementações

1. Nunca deduzir o caminho físico a partir do índice.
2. Nunca deduzir dependência ou parentesco semântico apenas pela proximidade dos números.
3. Preservar os índices § existentes ao reorganizar, resumir ou apresentar o projeto.
4. Interpretar \`.0\` como entrada de conjunto/subdivisão; não presumir que seja sempre uma pasta.
5. Quando houver caminho físico, ler o valor persistido em \`path\`; não inventar ou reconstruir o caminho a partir do nome.
6. Manter separados o endereço lógico, o caminho físico, a classificação do conteúdo e as relações entre elementos.
7. Se um conjunto crescer muito, considerar um mapa de subprojeto vinculado em vez de aprofundar indefinidamente um único índice.
8. Se houver ambiguidade sobre a posição ou relação de um elemento, perguntar ao usuário em vez de reorganizar silenciosamente.

## 8. Relação com resumos e materiais didáticos

A árvore também pode servir de fonte para diferentes apresentações do mesmo conhecimento:

- um capítulo inicial com uma visão resumida do conteúdo inteiro;
- capítulos seguintes organizados na ordem dos índices e com explicações detalhadas;
- materiais introdutórios, intermediários ou avançados;
- aprofundamentos de assuntos específicos sem perder o vínculo com a estrutura maior.

O resumo é uma forma de apresentar a árvore, não precisa ser uma segunda árvore independente. Ao gerar um resumo, a IA deve preservar referências aos índices de origem para que o leitor possa localizar o conteúdo detalhado.

---

**Regra central:** § indica onde o elemento está na organização lógica; \`path\` indica onde ele está no armazenamento físico. Um não substitui o outro.

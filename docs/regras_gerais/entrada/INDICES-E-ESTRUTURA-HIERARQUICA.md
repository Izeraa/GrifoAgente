# Sistema de índices § — hierarquia, conjuntos e endereçamento

> **Documento de referência da semântica dos índices do Grifo Agent.**
>
> Este documento registra a regra explicada pelo criador do sistema. Ele separa a intenção conceitual do usuário do que o código já implementa hoje.

## 1. O que o símbolo § representa

O símbolo **§** identifica um índice: um endereço que localiza um elemento dentro de uma estrutura hierárquica.

O índice descreve **onde o elemento está na organização**, não o que ele significa. O nome, a classificação e as relações semânticas são informações distintas.

Exemplos de escrita conceitual:

- `§ 1`
- `§ 1.1.0`
- `§ 1.1.1`
- `§ 1.1.2`
- `§ 1.2`
- `§ 1.3`

O ponto separa segmentos do endereço. Cada segmento acrescenta uma posição ou nível à localização.

## 2. O significado especial de .0

O segmento final **`.0`** marca a entrada de um conjunto: uma pasta, agrupamento ou recipiente que contém outros elementos.

Ele não precisa corresponder a uma pasta física do computador. Conforme o contexto, pode representar também uma seção, um parágrafo ou outro agrupamento lógico.

Exemplo:

```text
§ 1       Pasta ou elemento de nível superior
└── § 1.1.0   Conjunto/pasta contido em § 1
    ├── § 1.1.1   Primeiro elemento dentro do conjunto
    └── § 1.1.2   Segundo elemento dentro do conjunto

§ 1.2     Próximo elemento no nível de § 1, fora de § 1.1.0
§ 1.3     Outro elemento no mesmo nível
```

A leitura é:

1. `§ 1` identifica o elemento ou pasta de referência.
2. `§ 1.1.0` identifica um conjunto contido nele.
3. `§ 1.1.1` e `§ 1.1.2` identificam elementos dentro desse conjunto.
4. Ao sair desse conjunto e voltar ao nível anterior, a sequência continua em `§ 1.2`, `§ 1.3` etc.

Portanto, o `.0` não é apenas mais um número de item: ele marca o recipiente/conjunto. Os elementos contidos recebem posições próprias.

## 3. Irmãos não são automaticamente relacionados

**A proximidade dos números não prova relação semântica.**

Dois elementos podem estar no mesmo nível, sob o mesmo recipiente, sem que um explique, dependa, chame ou tenha qualquer relação de conteúdo com o outro.

Por exemplo, `§ 1.2` e `§ 1.3` são posições vizinhas na organização. Isso não significa que seus conteúdos sejam relacionados. Da mesma forma, duas pastas de primeiro nível podem ser áreas independentes.

É necessário distinguir:

- **Relação estrutural:** um elemento está contido em outro; isso explica a posição na hierarquia.
- **Relação semântica ou funcional:** dois elementos dependem um do outro, trabalham juntos, chamam funções, incluem conteúdo ou mantêm outra conexão explícita.
- **Coincidência de nível/posição:** dois elementos são irmãos ou aparecem próximos na numeração; isso, sozinho, não cria relação semântica.

No Grifo, as setas do grafo representam relações explícitas entre nós. A hierarquia não deve ser usada para inventar dependências que não foram registradas.

## 4. A estrutura pode organizar qualquer escala

A regra não é exclusiva de projetos de software. O mesmo mecanismo pode organizar:

- um projeto e suas pastas;
- uma apostila e seus capítulos;
- uma matéria e suas submatérias;
- um capítulo e seus assuntos;
- um assunto e suas subdivisões;
- uma seção, um parágrafo ou um conjunto de fórmulas.

Uma apostila pode ser tratada como projeto. Um capítulo dentro dela também pode ser tratado como projeto independente, mantendo um vínculo com a estrutura maior. Um assunto também pode ser subdividido recursivamente.

O tipo do conteúdo não determina a regra do índice. A classificação informa o tipo do elemento; o índice informa sua localização.

## 5. Índice, classificação, relações e profundidade são dimensões diferentes

Não misturar estes conceitos:

| Conceito | Para que serve |
|---|---|
| **§ Índice** | Endereçar/localizar um elemento na hierarquia. |
| **Classificação** | Informar o tipo do elemento: pasta, arquivo, matéria, capítulo, fórmula, conceito etc. |
| **Relações** | Registrar conexões explícitas entre elementos, inclusive entre ramos diferentes. |
| **Cavalos ♘** | Classificar a profundidade/complexidade do conteúdo, não sua posição na árvore. |
| **Legendas** | Registrar características e significados específicos, como as convenções do Livro das Legendas. |

Um assunto de cinco cavalos pode ter muitas subdivisões; o número de cavalos não limita o tamanho da árvore. Da mesma forma, um índice profundo não significa automaticamente que o conteúdo é avançado.

## 6. Como os índices ajudam a produzir resumos

A estrutura hierárquica também foi pensada para organizar materiais em diferentes níveis de detalhe.

Uma possibilidade é produzir:

1. **Capítulo inicial de visão geral:** um resumo condensado do conjunto, apresentando os principais tópicos e como o material está organizado.
2. **Capítulos seguintes:** os mesmos tópicos desenvolvidos na ordem da árvore, com explicações e subdivisões detalhadas.
3. **Aprofundamentos:** expansão de um assunto sem obrigar o resumo inicial a carregar todos os detalhes.

A árvore oferece a ordem e a estrutura para essa organização. A geração automática de resumos a partir dela é uma capacidade a desenvolver; não deve ser considerada pronta apenas porque os índices já existem.

## 7. Implementação atual no Grifo Agent

Esta seção descreve o código observado, não amplia a semântica definida pelo usuário.

- Cada árvore/subprojeto é armazenado em um arquivo SQLite próprio em `trees/<nome>.sqlite`.
- `tree_nodes.idx` armazena o endereço como uma lista JSON de segmentos.
- O editor trabalha com até **cinco posições de índice por nó** (Indice1–Indice5); o salvamento limita a lista a cinco segmentos.
- A varredura de filesystem representa diretórios com um segmento final `.0` e arquivos com sua posição.
- Na varredura atual, o primeiro segmento usa três dígitos (por exemplo, `001`); os segmentos seguintes usam a numeração simples. Exemplos conceituais deste documento usam `1` para facilitar a leitura.
- A raiz de uma varredura recebe o código `000.0`.
- `parent_id` e a seta `contains` registram a contenção estrutural dos nós.
- `tree_arrows` também registra relações explícitas como `includes`, `calls`, `depends_on` e `coexists`. A relação `coexists` é simétrica.
- Um nó pode apontar para outro mapa SQLite por meio de `link`; o mapa vinculado pode ser incluído no contexto enviado à IA.

### Limites que não devem ser escondidos

- O limite de cinco segmentos é uma limitação atual do armazenamento/editor, não uma afirmação de que o conhecimento só pode ter cinco níveis.
- O código atual limita/trunca a lista de índices a cinco segmentos. A criação automática de um novo mapa quando a profundidade excede esse limite **não está implementada como consequência automática da truncagem**; o vínculo para outro mapa precisa existir.
- A varredura automática de filesystem cria o marcador `.0` para diretórios reais. Usar `.0` em parágrafos ou agrupamentos puramente lógicos é parte da semântica conceitual, mas não é criado automaticamente pela varredura de pastas.
- A geração automática do capítulo-resumo a partir da árvore ainda é uma evolução futura.

## 8. Regras para futuras IAs e implementações

1. Preserve o símbolo `§` e a semântica do endereço hierárquico.
2. Não trate `.0` como um arquivo comum: ele marca um conjunto/recipiente.
3. Não interprete números vizinhos como dependência ou relação semântica.
4. Não invente relações entre ramos. Consulte as setas/relações explícitas.
5. Não confunda índice com classificação, cavalos ou legendas.
6. Não reduza a árvore a uma hierarquia fixa de matérias: projetos, capítulos, assuntos e subdivisões podem usar a mesma estrutura.
7. Não aumente nem altere o limite técnico de cinco posições sem documentar a mudança, atualizar a leitura dos mapas antigos e testar importação, exportação, varredura e contexto enviado à IA.
8. Ao produzir resumos, preserve a ordem dos índices e separe visão geral de desenvolvimento detalhado.
9. Quando uma regra não estiver clara, pergunte ao criador em vez de preencher a lacuna com uma convenção presumida.

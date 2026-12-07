# Arquitetura de índices lógicos e Tree Builder

## Decisão arquitetural

O Grifo usa índices lógicos e árvores como mecanismos complementares e independentes.

O índice § foi criado principalmente para separar e localizar sistemas de um projeto. Não é um mecanismo para impor a estrutura de diretórios. A Árvore continua sendo uma funcionalidade importante para visualizar hierarquias e conexões, mas não é pré-requisito para a existência nem para a consulta dos índices.

### Responsabilidades

| Componente | Responsabilidade |
|---|---|
| Índice § | Identidade/endereço lógico de uma divisão do projeto |
| Catálogo lógico | Pesquisa e cadastro das divisões e suas associações |
| Tree Builder | Visualização hierárquica e em grafo |
| SQLite | Fonte persistente de índices, caminhos associados, relações e dados |
| Sistema de arquivos | Local físico real dos arquivos |

**Regra:** o índice identifica; o SQLite recupera os dados; a árvore visualiza; o filesystem guarda os arquivos.

## 1. Índices lógicos

Um projeto pode ser dividido em sistemas e subsistemas:

    § 1   — WolfStorm
    § 1.1 — WolfStorm DSL
    § 1.2 — DogRock
    § 1.3 — FoxHat
    § 1.4 — Hamster

Os códigos podem ter de um a cinco componentes numéricos. Dois ou três níveis normalmente bastam. Os níveis 4 e 5 ficam disponíveis para divisões excepcionalmente específicas, sem obrigação de uso.

- A quantidade de divisões irmãs não tem limite equivalente de profundidade.
- Um índice pode representar um sistema, subsistema ou conjunto lógico.
- O sufixo .0 pode marcar um conjunto que contém subdivisões, mas não exige uma pasta física.
- O código não é um caminho nem informa sozinho a função técnica do componente.
- Prefixo, ordem e proximidade numérica não provam dependência.
- Um mesmo índice pode agrupar vários arquivos e nós visuais.
- Um índice pode existir sem árvore; um nó de árvore pode existir sem índice.

## 2. Local físico e funções

O índice não é usado para reconstruir caminhos. Os caminhos são registrados separadamente no SQLite e podem apontar para diretórios fisicamente distantes.

| Índice | Sistema | Local físico |
|---|---|---|
| § 1.1 | WolfStorm DSL | /WolfStorm/ |
| § 1.2 | DogRock | /Creator/DogRock/ |
| § 1.3 | FoxHat | /Creator/FoxHat/ |
| § 1.4 | Hamster | /Runtime/Hamster/ |

A consulta de um índice permite recuperar as associações de arquivos e, por meio do indexador de projetos já existente, consultar símbolos e funções. O catálogo não duplica o conteúdo dos arquivos.

## 3. Modelo SQLite

As tabelas são criadas no banco principal GrifoAgente/grifo.sqlite3.

### logical_indices

- project_key: identidade do workspace/projeto.
- code: código § normalizado, sem o símbolo visual.
- name, classification, description: identificação e contexto humano.
- Restrição única por project_key + code.

### logical_index_nodes

- Liga um índice a um nó de um mapa visual.
- Guarda tree_name e tree_node_id.
- Permite que vários nós apontem para o mesmo índice.

### logical_index_files

- Guarda caminhos físicos associados diretamente a um índice.
- Funciona mesmo quando o projeto não possui uma árvore visual.
- Registra opcionalmente o mapa/nó que originou a associação para permitir sincronização.

### logical_index_relations

- Liga dois índices por uma relação explícita.
- Tipos aceitos: contains, includes, calls, depends_on, coexists.
- Não cria relações automaticamente com base nos códigos.

Os mapas da Árvore continuam em bancos próprios em GrifoAgente/trees/. A separação entre o catálogo e os mapas evita que a exclusão ou a ausência de um mapa apague a identidade lógica do sistema.

## 4. Relação com o Tree Builder e SVG

A árvore possui sua própria hierarquia visual (parent_id) e suas próprias relações (tree_arrows). Ela pode representar diretórios, sistemas, documentos, capítulos ou conhecimento.

Os cinco campos § exibidos nos nós são opcionais e editáveis manualmente. O botão Registrar § sincroniza os códigos preenchidos com o catálogo central. Não existe mais numeração automática baseada na posição física das pastas ou nas setas contains.

A varredura de diretórios continua criando nós e relações de contenção para desenhar a árvore, mas não inventa códigos lógicos. O usuário pode construir a árvore primeiro, atribuir índices depois ou manter um mapa sem índices.

O SVG atual mantém os cinco campos. A distribuição visual em duas ou três filas pode ser alterada futuramente sem mudar o formato, a profundidade permitida ou o SQLite.

## 5. Recuperação de contexto pela IA

O Context Builder pesquisa o catálogo pelo identificador do workspace e cruza os códigos, nomes, descrições e caminhos associados com os termos da tarefa. Os resultados são apresentados como contexto recuperado, não como prova de que o conteúdo do arquivo continua atualizado.

O manifesto da Árvore também pode incluir o catálogo lógico do projeto. A IA recebe separadamente:
- a divisão lógica identificada pelo §;
- os caminhos físicos associados;
- a hierarquia visual e as relações explícitas;
- os símbolos/funções já indexados pelo Grifo.

A IA não deve inferir que dois componentes dependem um do outro só porque os códigos são próximos.

## 6. API implementada

| Método | Rota | Função |
|---|---|---|
| GET | /api/indices?project=... | Lista índices do projeto; aceita q para filtrar |
| POST | /api/indices | Cria ou atualiza um índice sem exigir árvore |
| POST | /api/indices/{id}/files | Associa caminho físico diretamente ao índice |
| DELETE | /api/indices/files/{file_id} | Remove associação de arquivo |
| GET | /api/indices/{id} | Detalhes, caminhos/nós associados e relações |
| GET | /api/indices/manifest?project=... | Manifesto textual |
| PUT | /api/indices/maps/{tree_name} | Sincroniza associações de um mapa |
| POST | /api/indices/relations | Cria relação explícita entre dois índices |
| DELETE | /api/indices/relations/{id} | Remove relação |
| DELETE | /api/indices/{id} | Remove índice e associações |

A sincronização de um mapa remove apenas as associações daquele mapa e as recria com os dados atuais. Não apaga índices independentes nem relações do catálogo.

## 7. Regras para futuras implementações

1. Não derivar o código § do caminho físico.
2. Não derivar caminhos físicos do código §.
3. Não obrigar um índice a possuir nó na árvore.
4. Não obrigar um nó da árvore a possuir índice.
5. Não inferir dependências por prefixo, ordem ou proximidade.
6. Não impor cinco níveis a todos os projetos; cinco é apenas a profundidade operacional inicial aceita.
7. Preservar os índices e associações ao reorganizar a apresentação visual.
8. Manter a árvore como ferramenta de visualização e navegação, não como proprietária do catálogo lógico.
9. Consultar os caminhos e funções reais no SQLite/indexador antes de afirmar que um sistema contém determinado arquivo ou função.
10. Em caso de ambiguidade sobre a classificação ou relação de um sistema, solicitar decisão humana.

## Regra central

**Índice § identifica a divisão lógica. SQLite conhece os dados e os caminhos associados. Tree Builder constrói a representação visual. Nenhum desses mecanismos deve fingir ser o outro.**

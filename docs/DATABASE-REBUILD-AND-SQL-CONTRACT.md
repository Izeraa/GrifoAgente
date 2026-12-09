# Grifo Agent — Reconstrução dos bancos e contratos SQL

**Status:** decisão arquitetural aprovada para orientar a reconstrução  
**Escopo atual:** núcleo interno do Grifo Agent  
**Persistência:** SQLite, acessada pela camada Rust  
**Documento normativo:** define como os bancos novos devem ser projetados, criados, documentados e validados.

---

## 1. Objetivo

O Grifo Agent não deve apenas armazenar dados em SQLite. Ele precisa compreender o propósito de cada banco, conhecer seu esquema real, entender as relações entre tabelas e saber quais operações pode executar.

Um banco não é considerado integrado apenas porque o arquivo SQLite existe, porque uma conexão consegue abri-lo ou porque existe um TXT com seu nome. A integração só é válida quando o Grifo consegue identificar o banco, explicar sua finalidade, inspecionar seu esquema, utilizar as operações oficiais e validar os resultados.

## 2. Decisão sobre os bancos antigos

Os bancos existentes antes desta reconstrução são considerados **legados até que sejam completamente compreendidos**.

Regras obrigatórias:

1. Não migrar automaticamente dados antigos para os bancos novos.
2. Não reutilizar automaticamente o esquema antigo como modelo para o esquema novo.
3. Não apagar nem sobrescrever bancos antigos.
4. Quando um banco antigo não estiver totalmente compreendido, preservá-lo em uma pasta bkp com identificação de origem.
5. Registrar no manifesto o nome original, caminho de origem, destino do backup, data, tamanho, hash e resultado da verificação.
6. Nunca copiar um banco em uso por simples cópia de arquivo sem garantir consistência. Usar a API de backup do SQLite ou procedimento seguro que considere WAL/SHM e conexões abertas.
7. Não apagar arquivos -wal ou -shm enquanto houver conexões ou operações ativas.
8. A cópia de backup deve ser aberta em modo somente leitura para verificar que é um SQLite válido e que sua integridade pode ser conferida.
9. A existência de um backup verificado não autoriza apagar o original. A preservação do original é a regra, salvo decisão posterior explícita.

Os bancos antigos podem ser inspecionados para compreender comportamentos e recuperar decisões arquiteturais. Isso não significa que seus registros serão importados.

## 3. Escopo atual: núcleo do Grifo

Neste momento, não há projetos externos usando o Grifo Agent. Portanto, a reconstrução começa pelos bancos do próprio núcleo.

Não criar agora bancos para workspaces ou projetos externos sem uma necessidade concreta. A arquitetura deve permitir bancos independentes por workspace no futuro, mas essa capacidade não deve complicar a reconstrução inicial.

A separação conceitual permanece:

- **Código e documentação de desenvolvimento:** repositório do Grifo Agent.
- **Dados operacionais centrais:** diretório de dados do Grifo, organizado em Database/.
- **Backups de bancos antigos:** diretório Database/bkp/, com manifesto e identificação de origem.
- **Bancos de workspaces:** somente quando houver workspace que realmente precise deles.
- **Histórico documental:** permanece separado dos bancos operacionais. Ler histórico não concede autorização para alterá-lo.

## 4. Regra dos três documentos TXT por banco

Cada banco novo deve ter, no mínimo, três documentos TXT correspondentes. Os nomes devem identificar inequivocamente o banco.

Exemplo ilustrativo:

    GrifoAgente/
    └── Database/
        ├── grifo.sqlite3
        ├── Grifo-SQL.txt
        ├── Grifo-REGRAS.txt
        ├── Grifo-FUNCOES.txt
        ├── DATABASE-REGISTRY.txt
        └── bkp/
            └── legacy-data-hora/
                └── BACKUP-MANIFEST.txt

### 4.1. NOME-SQL.txt — fonte SQL documentada

Deve conter o SQL completo e executável que constrói o esquema do banco, incluindo, quando aplicável:

- CREATE TABLE;
- CREATE INDEX e CREATE UNIQUE INDEX;
- CREATE TRIGGER;
- CREATE VIEW;
- constraints, chaves primárias e estrangeiras;
- valores padrão e verificações CHECK;
- tabelas de controle de versão e migração;
- configuração SQL necessária à inicialização, identificada separadamente do DDL.

O documento deve registrar:
- nome e finalidade do banco;
- versão do esquema;
- versão do SQLite mínima, se houver requisito;
- data e responsável pela definição;
- ordem de execução dos blocos;
- dependências entre objetos;
- hash/checksum do SQL aplicado, quando disponível;
- histórico de alterações por versão.

**Exigência:** o SQL documentado deve corresponder ao SQL efetivamente usado para criar o banco. Não escrever um SQL ilustrativo e apresentá-lo como se fosse o SQL real.

### 4.2. NOME-REGRAS.txt — contrato estrutural e semântico

Deve explicar em linguagem clara:

- finalidade do banco e o que não pertence a ele;
- responsabilidade/proprietário do domínio;
- cada tabela e por que existe;
- cada coluna, tipo, nulabilidade e significado;
- chaves primárias e estrangeiras;
- cardinalidade e sentido dos relacionamentos;
- índices e quais consultas aceleram;
- regras de integridade e invariantes;
- dados permanentes, dados derivados e dados reconstruíveis;
- regras de retenção e preservação;
- comportamentos proibidos;
- estratégia de evolução do esquema.

Não basta repetir os nomes das colunas. O texto deve explicar o significado e o uso dos dados.

### 4.3. NOME-FUNCOES.txt — contrato operacional

Deve listar as operações autorizadas para aquele banco:

- nome da operação;
- finalidade;
- módulo Rust responsável;
- parâmetros e seus tipos;
- retorno;
- tabelas consultadas ou modificadas;
- transações e efeitos colaterais;
- erros possíveis;
- validações realizadas;
- permissões necessárias;
- exemplos de uso;
- testes que comprovam o comportamento.

As IAs e módulos devem utilizar as funções/repositórios oficiais. Não devem contornar a camada de domínio com SQL livre em qualquer módulo.

## 5. SQL versionado e histórico de alterações

O esquema evolui por migrações explícitas e ordenadas.

Cada alteração deve registrar:
- identificador sequencial da migração;
- versão anterior e versão resultante;
- objetivo;
- SQL exato executado;
- data;
- checksum;
- resultado da aplicação;
- testes e validações executados.

O estado da versão instalada deve ser verificável por metadados SQLite, por exemplo PRAGMA user_version, e/ou por uma tabela de controle de migrações definida no próprio esquema.

Não editar silenciosamente o SQL histórico de uma versão já aplicada. Uma mudança posterior deve gerar nova migração. O documento de criação representa a construção inicial; o histórico de migrações explica a evolução.

## 6. Registro central: DATABASE-REGISTRY.txt

O registro central deve catalogar todos os bancos operacionais conhecidos pelo Grifo.

Para cada banco, informar:
- identificador estável;
- nome lógico;
- caminho atual;
- finalidade;
- domínio responsável;
- versão do esquema;
- documento SQL;
- documento de regras;
- documento de funções;
- módulos Rust que possuem acesso;
- nível de acesso permitido;
- estado de validação;
- data da última inspeção.

O registro deve diferenciar claramente:
- banco operacional ativo;
- banco de workspace;
- banco legado arquivado;
- banco ausente;
- banco com esquema divergente;
- banco ainda não compreendido.

O inventário de arquivos e o inventário de esquemas são coisas diferentes. Encontrar um arquivo SQLite não significa compreender seu conteúdo.

## 7. Inteligência de bancos: o que o Grifo precisa saber fazer

O módulo responsável por Database Intelligence deverá oferecer, no mínimo, estas capacidades:

1. **Descobrir:** localizar os bancos registrados e detectar bancos SQLite não catalogados.
2. **Identificar:** associar o arquivo ao identificador lógico e à finalidade documentada.
3. **Inspecionar:** obter tabelas, colunas, tipos, defaults, constraints, índices, triggers, views e relações reais.
4. **Interpretar:** relacionar o esquema encontrado aos documentos SQL, REGRAS e FUNCOES.
5. **Explicar:** responder qual informação pertence a cada banco e como deve ser consultada.
6. **Operar:** encaminhar solicitações às APIs Rust autorizadas.
7. **Verificar:** comparar o esquema real com o esquema esperado e identificar divergências.
8. **Auditar:** registrar operações relevantes, erros, mudanças de versão e resultados de validação.

A documentação é uma fonte de conhecimento, não uma autorização irrestrita. As permissões e operações disponíveis devem ser verificadas pelo código.

## 8. Comparação entre documentação e SQLite real

A validação deve comparar, conforme aplicável:

- objetos em sqlite_master;
- PRAGMA table_info;
- PRAGMA foreign_key_list;
- PRAGMA index_list e PRAGMA index_info;
- definições SQL de índices, triggers e views;
- versão instalada do esquema;
- integridade do banco com PRAGMA integrity_check;
- consistência de chaves estrangeiras com PRAGMA foreign_key_check.

O comparador não deve depender apenas de igualdade textual: espaços, comentários e formatação podem variar. Deve comparar também a estrutura semântica dos objetos.

Resultados mínimos:
- **Conforme:** esquema real corresponde ao contrato.
- **Divergente:** há diferenças entre esquema real e esperado.
- **Incompleto:** não foi possível inspecionar ou comparar todos os elementos.
- **Não documentado:** banco ou objeto não possui contrato aprovado.
- **Inválido:** falha de integridade ou erro estrutural.

Uma divergência deve ser relatada com detalhes. O Grifo não deve alterar automaticamente o banco para fazê-lo coincidir com a documentação. Correções exigem migração explícita, backup seguro e autorização adequada.

## 9. Índices lógicos §, árvores e subprojetos

A arquitetura dos bancos também deve preservar a distinção entre a organização lógica do conhecimento e a localização física dos arquivos. Esta regra é obrigatória para o catálogo de índices, os bancos das árvores, o Database Intelligence e o Context Builder.

A especificação detalhada do formato § está em [INDICES-ARVORE-E-SUBPROJETOS.md](INDICES-ARVORE-E-SUBPROJETOS.md). Este contrato resume as invariantes que os bancos e seus módulos devem respeitar.

### 9.1. Índice lógico não é caminho físico

Cada elemento pode ter informações independentes:

- **Índice §:** endereço na organização lógica do projeto ou conhecimento.
- **Path:** localização física real de um arquivo ou diretório, quando existir.
- **Classificação/tipo:** o que o elemento representa (projeto, conjunto, arquivo, capítulo, assunto etc.).
- **Relações explícitas:** dependências, chamadas, inclusão, coexistência ou outras relações semânticas.
- **Mapa/árvore:** representação visual e hierárquica, que pode estar armazenada em banco separado.

É proibido calcular ou reconstruir um `path` a partir do índice §, do nome do elemento ou da posição na árvore. Também é proibido concluir dependência funcional apenas pela proximidade, ordem ou prefixo dos índices.

### 9.2. Significado da numeração e do marcador .0

O índice § organiza divisões lógicas. O sufixo `.0` identifica um conjunto/agrupamento que pode conter subdivisões; não significa obrigatoriamente uma pasta Linux. Um conjunto pode representar pasta, módulo, subprojeto, seção, capítulo ou outra unidade lógica.

O catálogo aceita atualmente de um a cinco componentes numéricos por índice. Esse limite operacional não limita a quantidade de elementos irmãos, a profundidade física dos diretórios nem a quantidade de mapas vinculados. Não preencher níveis artificiais apenas para atingir cinco componentes.

### 9.3. Exemplo de ramos lógicos em locais físicos diferentes

O projeto WolfStorm ilustra a regra:

| Índice lógico | Elemento | Path físico |
|---|---|---|
| § 1.1.0 | WolfStorm | `/WolfStorm/` |
| § 1.2.0 | DogRock — tradução para Vulkan | `/Creator/DogRock/` |
| § 1.3.0 | BatGalaxy — tradução para backend | `/Creator/BatGalaxy/` |

DogRock e BatGalaxy são ramos irmãos na organização lógica, embora estejam fisicamente fora de `/WolfStorm/`. A árvore lógica não exige que um subprojeto esteja dentro da pasta física do projeto principal. A numeração também não afirma, por si só, que DogRock ou BatGalaxy dependem de WolfStorm; qualquer dependência deve ser registrada como relação explícita.

### 9.4. Responsabilidade dos campos da árvore

Quando o banco de árvore utilizar os campos abaixo, seus significados não podem ser intercambiados:

- `idx`: código(s) § associado(s) ao nó, quando preenchido(s).
- `path`: caminho físico real registrado para o arquivo ou diretório.
- `node_type`: classificação física do nó, como arquivo ou diretório.
- `parent_id`: pai do nó na hierarquia visual/local daquele mapa. Não deve ser tratado automaticamente como caminho físico nem como dependência funcional entre subprojetos.
- `link`: referência/nome do mapa de outro subprojeto vinculado. Deve ser resolvido como vínculo entre mapas, não como subdiretório do caminho do nó atual.

A estrutura de nós, as setas/relações visuais, o catálogo § e as relações semânticas entre índices são dimensões diferentes. A existência de um nó ou mapa não prova que o índice lógico correspondente exista; a existência de um índice não exige um mapa visual.

### 9.5. Resolução de subprojetos pelo Context Builder

O Context Builder deve resolver o contexto seguindo a organização lógica e os registros de localização, não fazendo buscas presumidas dentro da pasta física do projeto pai.

Fluxo obrigatório:

1. Identificar o workspace/projeto lógico e consultar o catálogo § correspondente.
2. Localizar o índice ou conjunto relevante para a tarefa.
3. Recuperar os arquivos e caminhos associados diretamente ao índice, inclusive associações que não dependam de um mapa visual.
4. Se um nó possuir `link`, resolver o mapa de subprojeto pelo registro de mapas/bancos e abrir esse mapa de forma independente.
5. Consultar os nós, arquivos e relações explícitas do mapa vinculado.
6. Resolver cada `path` a partir do caminho físico efetivamente armazenado, validando sua existência e escopo de acesso.
7. Incluir no contexto as relações relevantes e preservar a origem de cada arquivo/trecho.
8. Informar quando um índice, mapa, vínculo ou caminho não puder ser resolvido; não inventar caminhos nem declarar o subprojeto ausente apenas porque não está sob o diretório do pai.

É proibido montar o caminho de DogRock como `/WolfStorm/Creator/DogRock/` apenas porque DogRock está logicamente subordinado ao projeto WolfStorm. O caminho deve vir do registro físico correspondente.

### 9.6. Requisitos de persistência e integridade

O contrato do banco que armazena índices/árvores deve documentar:
- como índices § são identificados e validados;
- como um índice é associado a arquivos e nós;
- como são armazenados e resolvidos os caminhos físicos;
- como mapas e subprojetos são identificados e vinculados;
- o significado exato de `parent_id` e `link`;
- quais relações são hierárquicas, visuais ou semânticas;
- como o Context Builder consulta e resolve essas associações;
- como referências quebradas, caminhos ausentes e mapas não encontrados são detectados;
- quais operações Rust oficiais criam, atualizam, consultam e removem cada associação.

A documentação SQL deve refletir as tabelas, chaves e constraints reais. Não adicionar colunas ou relações presumidas apenas porque aparecem conceitualmente neste contrato; primeiro inspecionar o código e o esquema efetivo e então criar migração explícita, se necessária.

## 10. Limites de acesso e responsabilidade

- Cada banco tem um domínio responsável.
- Módulos de outros domínios solicitam operações pela API oficial, em vez de modificar tabelas diretamente.
- A leitura de uma tabela não implica permissão para alterá-la.
- Dados históricos, decisões manuais e registros permanentes não podem ser tratados como cache descartável.
- Índices derivados e reconstruíveis podem ter política própria, documentada.
- Segredos e credenciais nunca devem aparecer nos TXT, logs, relatórios ou exemplos.
- O Grifo deve informar quando não sabe interpretar um banco; não pode inventar o significado de tabelas ou colunas.

## 10. Fluxo obrigatório para reconstrução

1. Inventariar os arquivos SQLite existentes, sem modificá-los.
2. Identificar no código Rust quem abre, cria, consulta e altera cada banco.
3. Registrar o que está compreendido e o que permanece desconhecido.
4. Arquivar com segurança os bancos antigos que não forem totalmente compreendidos.
5. Projetar os bancos novos do núcleo a partir das responsabilidades reais dos módulos.
6. Revisar os esquemas, regras, permissões e relações.
7. Produzir os três TXT antes de considerar o banco integrado.
8. Criar o banco usando o SQL documentado.
9. Comparar a estrutura real com o contrato.
10. Implementar e conectar as APIs Rust responsáveis.
11. Testar operações, relações, integridade, recuperação e comportamento em falhas.
12. Atualizar o registro central e os documentos a cada alteração.

Não declarar uma etapa concluída sem evidência verificável.

## 11. Critérios de aceite

Um banco só pode receber estado **integrado e compreendido** quando:

- sua finalidade está definida;
- seu esquema foi criado a partir de SQL documentado;
- SQL, REGRAS e FUNCOES estão completos;
- o esquema real foi comparado com o contrato;
- as APIs Rust oficiais existem e estão conectadas;
- permissões e responsabilidades estão aplicadas;
- testes de leitura e escrita passaram;
- integridade e relações foram verificadas;
- o registro central aponta para os documentos corretos;
- o Grifo consegue explicar corretamente o que o banco guarda e como operá-lo.

---

**Princípio fundamental:** o Grifo Agent deve conhecer e compreender seus bancos de dados. A memória só tem valor operacional quando o agente consegue interpretar as informações e utilizá-las corretamente.

# Plano do gerenciador central de bancos SQLite

**Classificação:** futuro próximo  
**Estado:** [PLANEJADO]  
**Origem:** documento realocado da raiz de `docs/` durante a reorganização documental.

## Objetivo

Criar futuramente um módulo de código que seja a fonte explícita de conhecimento sobre os bancos SQLite do Grifo: quais bancos existem, para que servem, quais módulos são responsáveis por suas tabelas, como validar e como construir seus esquemas.

A implementação ainda não foi autorizada nesta etapa. Este documento registra o desenho desejado para evitar reconstruções improvisadas e perda de dados.

## Princípios obrigatórios

1. O código é a fonte executável do esquema; a documentação explica o código e o contrato.
2. Cada tabela e índice deve ter um módulo responsável identificado.
3. O gerenciador deve conhecer os bancos raiz, os bancos de projetos, os bancos de documentos e os bancos de árvores/subprojetos.
4. Um módulo não pode apagar ou substituir estruturas que não reconhece silenciosamente.
5. Antes de qualquer operação destrutiva, deve existir backup verificável e confirmação explícita.
6. Diagnóstico, reparo e reconstrução são operações diferentes e devem aparecer separadamente na interface.
7. A implementação deve reutilizar a infraestrutura de backup e migração já existente, em vez de criar um segundo mecanismo concorrente.
8. A documentação deve ser atualizada junto com qualquer alteração de esquema.

## Inventário conhecido no código atual

Os caminhos são centralizados em `src/storage/paths.rs`, incluindo a variável de ambiente `GRIFO_DATA_DIR`, o diretório de dados, os caminhos das árvores e os nomes dos bancos principais.

| Arquivo/local | Responsabilidade conhecida |
|---|---|
| `grifo.sqlite3` | Banco raiz compartilhado por diversos subsistemas do Grifo |
| `projects.sqlite3` | Catálogo e dados de projetos |
| `tasks.sqlite3` | Tarefas persistentes do agendador |
| `trees/*.sqlite` | Um banco independente para cada árvore/subprojeto |

O inventário atual também pode encontrar bancos legados em caminhos antigos. A presença de um arquivo legado não significa que ele deva ser apagado ou migrado automaticamente.

### Responsabilidades conhecidas por banco

- **`grifo.sqlite3`:** banco compartilhado por módulos como banco principal/histórico, índices lógicos, inteligência de tarefas e Sentinela. Não é um banco isolado por módulo.
- **`projects.sqlite3`:** gerenciado pelo subsistema de projetos em `src/modules/workspace/projects.rs`; contém catálogo de projetos, arquivos e símbolos.
- **`tasks.sqlite3`:** gerenciado por `src/storage/task_repository.rs`; contém tarefas e evidências persistentes.
- **`trees/*.sqlite`:** gerenciados por `src/tree.rs`; contêm nós, relações/setas, funções e metadados de cada árvore.

Essa lista é um inventário arquitetural inicial, não uma declaração de que todos os esquemas já foram integralmente catalogados. Antes da implementação, será necessário localizar todos os pontos de abertura de conexões e todos os comandos `CREATE TABLE`, `CREATE INDEX`, `ALTER TABLE` e migrações.

## Módulo planejado

Caminho proposto: `src/storage/database_manager.rs`.

Responsabilidades esperadas:

- catálogo de bancos e suas finalidades;
- identificação de esquemas e versões;
- associação entre tabelas, índices e módulos responsáveis;
- inspeção read-only e relatório de integridade;
- construção de estruturas ausentes;
- aplicação ordenada de migrações;
- backup e verificação antes de alterações;
- reconstrução controlada;
- registro dos resultados e erros sem expor credenciais;
- pontos de extensão para bancos de projetos e documentos.

O módulo deve coordenar os construtores/migradores específicos, não duplicar SQL em vários lugares nem assumir que todos os bancos compartilham o mesmo esquema.

## Operações que a interface deverá oferecer

### 1. Inspecionar

Operação somente de leitura. Lista os bancos encontrados, tamanho, integridade, versão/esquema reconhecido, tabelas conhecidas e objetos desconhecidos. Não altera arquivos.

### 2. Reparar / construir

- Criar bancos ou estruturas ausentes.
- Criar tabelas e índices que estejam faltando.
- Aplicar migrações incrementais conhecidas.
- Preservar registros existentes.
- Não apagar tabelas desconhecidas.
- Parar e apresentar diagnóstico quando encontrar conflito ou estrutura não reconhecida.
- Verificar integridade ao final.

### 3. Reconstruir do zero

- Exigir confirmação explícita e explicar quais bancos serão afetados.
- Criar backup verificável antes de qualquer substituição.
- Preservar o banco original no backup.
- Construir o esquema novo a partir das definições oficiais em código.
- Não apagar dados antigos nem backups automaticamente como parte da reconstrução.
- Validar integridade e registrar o resultado.
- Se o backup falhar, cancelar a operação destrutiva.

A reconstrução do zero não deve ser confundida com a reconstrução da árvore de arquivos de um projeto. São operações independentes.

## Backup e consistência

O projeto já possui infraestrutura em `src/storage/backup.rs` para snapshots verificáveis de bancos SQLite. O gerenciador deverá reutilizá-la e avaliar explicitamente a consistência do conjunto quando mais de um banco precisar ser alterado.

Um backup individual válido não prova automaticamente que vários bancos representam exatamente o mesmo instante. Se uma operação precisar de consistência entre bancos, o procedimento deverá coordenar a pausa/escrita ou usar uma estratégia transacional apropriada, documentando seus limites.

## Documentação ao lado do módulo

Quando o módulo for implementado, criar `src/storage/DATABASE-MANAGER.txt` junto dele. O arquivo deverá explicar:
- mapa dos bancos e caminhos;
- finalidade e proprietário de cada tabela;
- ordem de inicialização e dependências;
- versão e histórico de migrações;
- como adicionar um banco, tabela ou índice;
- como testar construção, reparo, backup e reconstrução;
- quais operações são somente leitura e quais alteram dados;
- como recuperar um backup.

A documentação não substitui testes nem definições de esquema no código. Os dois devem evoluir juntos.

## Sequência recomendada de implementação

1. Fazer inventário integral dos pontos de abertura e escrita SQLite.
2. Catalogar os esquemas reais e comparar com `docs/SQLITE-ARCHITECTURE.md`.
3. Criar testes para bancos vazios, bancos atuais, bancos antigos e objetos desconhecidos.
4. Implementar primeiro inspeção read-only.
5. Implementar construção/reparo preservando dados.
6. Integrar backup e validação.
7. Implementar reconstrução do zero, com confirmação e cancelamento seguro.
8. Integrar as ações à interface de Configurações.
9. Documentar os bancos de projetos e documentos quando esses subsistemas forem introduzidos.

**Status:** planejamento aprovado pelo usuário; implementação adiada. Os dois modos — reparar/construir e reconstruir do zero — foram escolhidos, mas ainda não implementados.

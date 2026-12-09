VERDADES — DATABASE
====================

Esta pasta reúne as verdades verificáveis sobre os bancos de dados do Grifo Agent.

O nome Database identifica o assunto: bancos SQLite, seus schemas, regras de propriedade e preservação, e as funções Rust que realmente os acessam.

ESTRUTURA
- DATABASE-REGISTRY.txt: inventário dos bancos encontrados, caminhos, estados de inspeção e localização da documentação.
- DATABASE-RULES.txt: regras gerais para preservar, inspecionar e utilizar bancos.
- <nome>+sql.txt: estrutura física observada no próprio SQLite, incluindo user_version, integridade, DDL, tabelas, colunas, índices e FKs declaradas.
- <nome>+regras.txt: finalidade, propriedade dos dados, ciclo de vida, permissões e regras de preservação.
- <nome>+FUNCOES.txt: módulos e funções Rust que leem, escrevem ou mantêm o banco, com limites de rastreamento explícitos.

ORGANIZAÇÃO DOS CAMINHOS
Os três arquivos de cada banco ficam juntos, sem uma pasta individual por banco. Subpastas representam a localização de origem e evitam colisões entre bancos de mesmo nome.

Exemplo de banco central:
Database/memory.sqlite3
Gera:
docs/verdades/Database/memory+sql.txt
docs/verdades/Database/memory+regras.txt
docs/verdades/Database/memory+FUNCOES.txt

Exemplo de banco de árvore:
Database/trees/Projeto.sqlite
Gera os arquivos Projeto+sql.txt, Projeto+regras.txt e Projeto+FUNCOES.txt em docs/verdades/Database/trees/.

Bancos de workspaces externos são separados em docs/verdades/Database/workspaces/<workspace>/.

REGRA OBRIGATÓRIA PARA TODOS OS BANCOS (.sqlite / .sqlite3)
1. Todo banco ativo criado pelo Grifo fica em Database/ (centrais: Database/<nome>.sqlite3; árvores: Database/trees/<nome>.sqlite) e deve estar registrado em src/storage/paths.rs e src/storage/catalog.rs.
2. Todo banco ativo (e o modelo trees/_modelo-tree-v1 para árvores por workspace) DEVE possuir seus três arquivos em docs/verdades/Database/:
   - <nome>+sql.txt
   - <nome>+regras.txt
   - <nome>+FUNCOES.txt
3. O trio não é opcional: testes automatizados em Rust (cargo test) e o verificador scripts/gerar-verdades-database.py --check garantem que nenhum banco exista no catálogo sem os três documentos correspondentes.
4. Todo banco ativo novo deve usar PRAGMA user_version=1, criação transacional, validação de schema, busy_timeout, PRAGMA foreign_keys=ON e política explícita de WAL. Bancos legados (como grifo.sqlite3) ou em Database/bkp/ ficam fora do runtime ativo.

CRITÉRIO DE VERDADE
O schema vem do SQLite real. A responsabilidade funcional vem do catálogo e deve ser confirmada no código Rust. O nome do banco, sozinho, nunca prova seu conteúdo ou finalidade.

A documentação é derivada e não autoriza migração, reparo, exclusão, renomeação ou escrita no banco. Bancos desconhecidos ou com versão não reconhecida permanecem bloqueados até que seu contrato seja compreendido.

WAL e SHM pertencem ao ciclo de vida do SQLite e não devem ser apagados manualmente.

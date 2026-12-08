GRIFO AGENT — CONTRATO DA DATABASE INTELLIGENCE
================================================

OBJETIVO
A Database Intelligence mantém documentação verificável dos bancos SQLite sem substituir
os módulos proprietários, sem inferir semântica a partir do nome das tabelas e sem modificar
os bancos inspecionados.

FONTE DE VERDADE
1. O schema físico real é obtido do próprio SQLite (sqlite_master e PRAGMAs).
2. O catálogo Rust declara responsabilidade, proprietário, leitores, escritores e ciclo de vida.
3. O código Rust é a fonte para confirmar fluxos e funções específicas.
4. Os TXT são relatórios derivados. Se houver divergência, não corrigir o banco automaticamente.

TRÊS DOCUMENTOS POR BANCO
Todos os relatórios TXT ficam versionados em docs/verdades/Database/. A estrutura espelha as subpastas de origem do banco, sem criar uma pasta individual para cada arquivo SQLite:
- <nome>+sql.txt: user_version, integrity_check, foreign_key_check, DDL, colunas, constraints
  expressas no DDL, FKs e índices observados.
- <nome>+regras.txt: finalidade declarada, propriedade dos dados, reconstruibilidade e políticas
  de preservação, escrita e relacionamento.
- <nome>+FUNCOES.txt: módulos escritores e leitores declarados pelo catálogo, limites do que foi
  rastreado e indicação de onde confirmar chamadas, transações e endpoints.

A estrutura de documentação espelha o caminho relativo do banco, mantendo o nome-base nos três arquivos.
Exemplo: Database/trees/Projeto.sqlite gera docs/verdades/Database/trees/Projeto+sql.txt, Projeto+regras.txt e Projeto+FUNCOES.txt.
Bancos de workspaces externos ficam em docs/verdades/Database/workspaces/<workspace>/<caminho relativo>/ para evitar colisões.

POLÍTICA DE INSPEÇÃO
- Somente leitura; nunca abre bancos em modo de escrita.
- Não lê registros de domínio; examina schema e metadados SQLite.
- Nesta versão, apenas user_version=1 recebe inspeção física completa.
- Versões desconhecidas recebem estado BLOQUEADO e relatório de motivo; não são migradas.
- Banco ilegível recebe registro de erro, sem tentativa de reparo.
- grifo.sqlite3 legado, Database/bkp e Database/backups ficam fora do inventário ativo.
- A pasta specs não é percorrida como fonte de bancos.
- Arquivos WAL/SHM pertencem ao ciclo de vida SQLite e não são removidos manualmente.

SEMÂNTICA E LIMITES
O catálogo identifica bancos centrais apenas quando estão diretamente na raiz Database/.
Bancos de workspaces são independentes e não recebem a semântica de um banco central só
porque possuem o mesmo nome de arquivo. Árvores em Database/trees/*.sqlite usam o contrato
específico de Tree por workspace.

O catálogo declara módulos e responsabilidades, mas não prova que todas as funções internas
foram rastreadas. FUNCOES.txt deve deixar explícito esse limite. Para uma auditoria funcional
completa, ainda é necessário mapear funções públicas/privadas, chamadores, transações,
endpoints, tratamento de erros e referências lógicas entre bancos.

DIFERENÇAS QUE NÃO PODEM SER COLAPSADAS
- work_tasks: missões solicitadas pelo usuário.
- tasks: jobs internos do scheduler.
- project_symbols: inventário de símbolos por workspace.
- code_symbols: índice técnico derivado do código.
- tree_functions: funções planejadas/registradas no mapa visual.
- code_symbols: símbolos efetivamente encontrados pela indexação.
- tree_nodes.parent_id: hierarquia genealógica.
- tree_arrows: relações lógicas explícitas.
- Referências por ID, caminho ou chave textual entre bancos não são FKs físicas automaticamente.

PRESERVAÇÃO
Nenhum banco é movido, apagado, renomeado, recriado ou migrado pela geração de documentação.
Nenhum dado é removido para fazer um teste passar. A reconstrução de um banco só pode ocorrer
em um arquivo novo, com schema versionado, teste de integridade e plano explícito de adoção.
Bancos históricos permanecem preservados até decisão explícita do usuário.

ESTADO DE VALIDAÇÃO
A presença de +sql.txt não significa que o significado funcional esteja totalmente validado.
Registrar separadamente:
- observado: schema, colunas, DDL, PRAGMAs e integridade;
- declarado: responsabilidade e módulos indicados pelo catálogo;
- confirmado: fluxo verificado no código e nos testes;
- pendente: significado, relação ou comportamento ainda não demonstrado.

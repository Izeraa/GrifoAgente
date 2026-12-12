VERDADES — DATABASE
====================

Esta pasta reúne as verdades verificáveis sobre os bancos de dados do Grifo Agent.

O nome Database identifica o assunto: bancos SQLite, seus schemas, regras de propriedade e preservação, e as funções Rust que realmente os acessam.

ESTRUTURA DA DOCUMENTAÇÃO

- DATABASE-REGISTRY.txt: inventário dos bancos encontrados, caminhos, estados de inspeção e localização da documentação.
- DATABASE-RULES.txt: regras gerais para preservar, inspecionar e utilizar bancos.
- <nome>+sql.txt: estrutura física observada no próprio SQLite, incluindo user_version, integridade, DDL, tabelas, colunas, índices e FKs declaradas.
- <nome>+regras.txt: finalidade, propriedade dos dados, ciclo de vida, permissões e regras de preservação.
- <nome>+FUNCOES.txt: módulos e funções Rust que leem, escrevem ou mantêm o banco, com limites de rastreamento explícitos.

CONTRATO DOCUMENTAL OBRIGATÓRIO

Todo banco SQLite do Grifo — central, global, de projeto, de árvore ou de outro subsistema — deve possuir documentação própria e atualizada em três partes:

1. <nome>+sql.txt
   Registra o schema observado no banco real: versão, integridade, tabelas, campos, tipos, valores padrão, chaves primárias e estrangeiras, índices, restrições e demais estruturas relevantes.

2. <nome>+regras.txt
   Registra a finalidade do banco, quem é proprietário dos dados, quais módulos podem acessá-lo, seu ciclo de vida, regras de integridade, preservação, versionamento e migração.

3. <nome>+FUNCOES.txt
   Registra os módulos, funções, rotas e operações que efetivamente criam, consultam, alteram ou mantêm os dados, incluindo limites conhecidos da análise.

O trio é obrigatório também para bancos novos. Não basta documentar apenas o schema: outras IAs e pessoas precisam entender tanto a estrutura quanto as regras e o código responsável por ela.

A documentação deve acompanhar o desenvolvimento:
- Mudança no schema exige atualizar +sql.txt.
- Mudança nas regras de dados, propriedade, integridade ou ciclo de vida exige atualizar +regras.txt.
- Mudança nas funções, rotas ou módulos de acesso exige atualizar +FUNCOES.txt.
- Banco ou comportamento ainda não inspecionado deve ser marcado explicitamente como não verificado; não preencher lacunas com suposições.

ORGANIZAÇÃO DOS ARQUIVOS DOCUMENTAIS

Os três arquivos de cada banco ficam juntos, sem exigir uma pasta individual por banco. Subpastas podem representar a localização de origem ou o escopo do banco e evitar colisões entre bancos de mesmo nome.

Exemplos de organização documental:

Banco central:
docs/verdades/Database/memory+sql.txt
docs/verdades/Database/memory+regras.txt
docs/verdades/Database/memory+FUNCOES.txt

Banco pertencente a um projeto:
docs/verdades/Database/workspaces/<workspace>/Projeto+sql.txt
docs/verdades/Database/workspaces/<workspace>/Projeto+regras.txt
docs/verdades/Database/workspaces/<workspace>/Projeto+FUNCOES.txt

A localização dos arquivos de documentação não determina onde o banco físico deve ficar.

PROPRIEDADE E LOCALIZAÇÃO DOS BANCOS

A localização física de cada SQLite deve seguir sua responsabilidade e o contrato de arquitetura correspondente. Não existe uma regra universal de que todo banco ativo pertence a Database/.

- Bancos internos e globais do próprio Grifo podem permanecer na área interna Database/.
- Bancos estruturais pertencentes a um projeto escolhido pelo usuário devem seguir a arquitetura definida para esse projeto: <raiz-do-projeto>/GrifoAgenteProjeto/ArquivosSqlite/.
- Bancos de árvore, Colmeia e outros subsistemas devem ter seu escopo (global ou por projeto) definido e documentado antes de qualquer mudança de caminho.
- Bancos externos ou de workspaces devem ter sua propriedade e localização registradas sem confundi-los com os dados internos do Grifo.

O catálogo e os resolvedores de caminhos devem refletir a localização real de cada banco. A documentação não autoriza mover bancos nem substitui a implementação desses resolvedores.

REGRAS DE CRIAÇÃO E VERSIONAMENTO

Todo banco novo deve ter uma política explícita de versão de schema, inicialização, validação, timeout, chaves estrangeiras, concorrência e journal/WAL. A versão inicial deve ser definida pelo contrato do próprio banco; não presumir que todos os bancos existentes ou futuros tenham a mesma versão.

A criação deve ser segura e transacional quando aplicável. Bancos existentes com versão desconhecida ou schema incompatível não devem ser sobrescritos ou reconstruídos silenciosamente.

Bancos legados e bancos em backup devem ser identificados como tais. Sua presença no repositório ou no disco não prova que façam parte do runtime ativo.

AUTOMAÇÃO E ESTADO REAL

O workflow .github/workflows/rust-validation.yml executa
python3 scripts/gerar-verdades-database.py --check em pushes e pull requests para main,
antes das verificações Rust.

O --check confere:
- se todos os bancos Active e PerWorkspace do catálogo estão mapeados em OWNERS e ORDER;
- se os bancos conhecidos têm correspondência entre catálogo, tabelas do DDL e documentação;
- se o trio +sql, +regras e +FUNCOES existe e não está vazio para cada schema conhecido, incluindo os modelos Tree e LEGO;
- se o arquivo +sql contém as instruções DDL extraídas do código;
- se as referências curadas e as rotas reconhecidas possuem evidências estáticas;
- se o schema extraído pode ser criado em SQLite temporário e passa por integrity_check, foreign_key_check e user_version.

LIMITES DO VERIFICADOR

- +regras.txt e +FUNCOES.txt são verificados quanto à existência e conteúdo não vazio; o --check ainda não prova que toda regra ou descrição de função continua semanticamente atualizada.
- A análise de funções e rotas é estática. SQL dinâmico, chamadas indiretas e formatos não reconhecidos podem escapar.
- Bancos em estado Planned ou Quarantine não são tratados como bancos ativos documentados pelo gerador.
- O modelo Tree/LEGO representa o schema comum; não inspeciona o conteúdo de cada arquivo de loja ou árvore real.
- --check cria bancos temporários fora do repositório para validar o DDL, mas não escreve nos bancos reais nem nos documentos versionados.

A automação reduz divergências detectáveis, mas não substitui revisão humana das regras de negócio e do mapa de funções após mudanças no comportamento.

CRITÉRIO DE VERDADE

O schema vem do SQLite real. A responsabilidade funcional vem do catálogo, da arquitetura e deve ser confirmada no código Rust. O nome do banco, sozinho, nunca prova seu conteúdo ou finalidade.

A documentação é derivada e não autoriza migração, reparo, exclusão, renomeação ou escrita no banco. Qualquer migração futura deve ser explícita, possuir estratégia de backup e preservar os dados existentes.

WAL e SHM pertencem ao ciclo de vida do SQLite e não devem ser apagados manualmente.

GRIFO AGENT — ORGANIZAÇÃO DA DOCUMENTAÇÃO
===========================================

A documentação do Grifo é dividida por horizonte e natureza da informação. As três pastas abaixo não são intercambiáveis.

1. docs/verdades/
   Estado real e verificável do projeto. Deve refletir código, arquivos, schemas, testes e decisões confirmadas. Não registrar planos como funcionalidades existentes.

2. docs/futuroproximo/
   Trabalho planejado para as próximas etapas. Cada proposta deve indicar objetivo, escopo, dependências, riscos e critérios de conclusão. O conteúdo não representa implementação concluída.

3. docs/futurolongo/
   Visão de longo prazo, arquitetura-alvo, pesquisas e ideias exploratórias. Hipóteses e possibilidades devem ser identificadas como tais; não são compromissos de implementação imediata.

REGRAS DE TRANSIÇÃO

- Uma proposta pode sair de futuro longo e entrar no futuro próximo quando ganhar prioridade e escopo.
- Uma tarefa concluída só passa a ser descrita como verdade depois de verificação adequada.
- A documentação de verdades deve registrar o estado observado, a origem da evidência e limitações conhecidas.
- Não apagar histórico documental só porque uma proposta mudou. Marcar como substituída ou arquivada quando necessário.
- Em caso de contradição, não escolher silenciosamente: conferir o código e registrar a divergência.

A pasta docs/verdades/Database/ contém a documentação verificável dos bancos SQLite, com inventário e arquivos <nome>+sql.txt, <nome>+regras.txt e <nome>+FUNCOES.txt.

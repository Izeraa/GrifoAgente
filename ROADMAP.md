# Roadmap evolutivo do Grifo Agent

Este arquivo descreve planejamento, não funcionalidades prontas.

## Fase 0 — preservar e inventariar

- [ ] Comparar branch remota com ZIPs/cópias anteriores.
- [ ] Reconciliar a Grifo Tree existente, se estiver na cópia local.
- [ ] Mapear tabelas SQLite antes de qualquer migração.
- [ ] Criar testes de regressão para configuração, histórico, rotas e ferramentas.
- [ ] Registrar contratos e APIs atuais.
- [ ] Fazer backup antes de alterar bancos ou arquivos locais versionados.

Saída: inventário reconciliado e baseline reproduzível.

## Fase 1 — conhecimento e continuidade

- [ ] Consolidar SQLite atual como base única.
- [ ] Criar migrações versionadas e reversíveis.
- [ ] Integrar Tree sem duplicar conhecimento.
- [ ] Implementar Handoff com checkpoints, tarefas, decisões, tentativas, erros e resumos.
- [ ] Distinguir conhecimento automático e conteúdo manual do usuário.
- [ ] Criar páginas de instruções do projeto ligadas à Tree/memória.
- [ ] Testar reinício e retomada de tarefas.

Critério: nova sessão/modelo recupera o estado sem inventar progresso nem duplicar Tree.

## Fase 2 — provedores e limites

- [ ] Definir contrato comum de provedor.
- [ ] Manter Llamafile como adaptador testado.
- [ ] Adicionar provedores apenas com configuração e testes reais.
- [ ] Testar erros HTTP, timeout, resposta inválida, modelo indisponível e limites.
- [ ] Configurar contexto e tokens por provedor/modelo.
- [ ] Separar limites de leitura HTTP, ferramenta e contexto.
- [ ] Dividir/resumir arquivos grandes.
- [ ] Perfis conservadores para modelos pequenos.

Critério: provedor só é declarado suportado após integração testada.

## Fase 3 — Mascarados 🎭

- [ ] Personas de prompt editáveis/versionadas.
- [ ] Explicitar que são papéis sobre modelos, não especialistas estruturais.
- [ ] Compartilhar Knowledge Core.
- [ ] Registrar modelo/persona de cada resultado.

## Fase 4 — Professores 👨‍🏫

Construir módulos reais, um por vez:
1. Analista: inspeção de estrutura, dependências, requisitos e especificações.
2. Implementador: alterações controladas, diff, arquivos tocados e execução autorizada.
3. Revisor/QA: revisão independente, testes e possibilidade de reprovar.

Cada Professor exige código, lógica, ferramentas, processos, acesso controlado à memória e resultados verificáveis. Prompt diferente não basta.

## Fase 5 — Orquestrador

- [ ] Distribuir tarefas e coordenar módulos.
- [ ] Controlar checkpoints, tentativas, interrupções e retomadas.
- [ ] Evitar alterações simultâneas conflitantes.
- [ ] Impedir ciclos infinitos.
- [ ] Exigir evidências antes de concluir tarefa.

Pode começar como controlador Rust determinístico; não precisa ser outro modelo caro.

## Fase 6 — VS Code local

- [ ] Extensão fina para conversar com Grifo local.
- [ ] Estado de conexão e pasta autorizada.
- [ ] Contexto enviado apenas sob ação do usuário.
- [ ] Diffs revisáveis antes de aplicar mudanças.
- [ ] Integrar Tree/Handoff quando contratos estiverem estáveis.

Detalhes em docs/VSCODE-INTEGRATION.md.

## Critérios gerais

Funcionalidade ligada ao código; testes com evidências; SQLite e dados anteriores preservados; sandbox mantido; modelos pequenos respeitados; documentação e changelog atualizados.

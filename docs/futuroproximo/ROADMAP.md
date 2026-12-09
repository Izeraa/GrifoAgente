# Roadmap do Grifo Agent 🦅

Estados: **Implementado** = código presente; **Validado** = executado com evidência; **Planejado** = ainda não implementado. Não confundir presença de código com funcionamento comprovado.

## Prioridade 0 — Estabilização e segurança

1. Executar `cargo fmt -- --check`, `cargo check` e `cargo test`; corrigir erros antes de ampliar o backend.
2. Criar testes automatizados para resolução de caminhos, symlinks, leitura parcial, patch, backup e conflitos.
3. Fazer testes HTTP contra o servidor Rust real e testes de integração com Llamafile e Ollama.
4. Revisar condições de corrida e TOCTOU nas operações de arquivo; confirmar a raiz autorizada no momento da operação.
5. Registrar resultados e limitações em `IMPLEMENTATION_STATUS.md`.

**Bloqueio de segurança:** não habilitar escrita em projetos importantes até validar os itens acima.

## Prioridade 1 — Workspace eficiente

- [x] Integrar inspeção Git somente leitura (status, diff, diff staged, histórico e branches) no backend e no runner. **Código presente; validação automatizada pendente.**
- [x] Indexar histórico Git no SQLite, relacionando commits e arquivos e permitindo pesquisa por assunto, autor e caminho. **Código presente; validação automatizada pendente.**
- Implementar checkpoints/commits controlados com aprovação explícita, diff prévio e trilha de auditoria; nunca habilitar comandos arbitrários ou operações destrutivas automáticas.

Fundação presente no backend, ainda sem validação Rust registrada:
- `GET /api/fs/read-range`: leitura de intervalos de linhas.
- `POST /api/fs/patch`: substituição literal única, com confirmação e backup.

Próximas entregas:
- [x] Integrar leitura parcial (`read_range`) e patch (`patch_file`) ao conjunto de ferramentas do runner. **Código presente; validação automatizada pendente.**
- Integrar busca de arquivos e símbolos com resultados compactos (caminho, linha, assinatura e resumo).
- Adicionar operações de criar/mover/renomear arquivo com política explícita e trilha de auditoria.
- Usar hash/versão esperada para impedir sobrescrita de alterações concorrentes.
- Retornar resultados compactos: caminho relativo, linhas, resumo, diff e evidência.

## Prioridade 2 — Catálogo e indexação incremental

- Catalogar arquivos com caminho relativo, tipo, tamanho, data de modificação e hash.
- Reindexar somente arquivos novos ou alterados; remover entradas obsoletas sem apagar notas manuais.
- Catalogar símbolos e funções com parser quando disponível e fallback textual claramente identificado.
- Relacionar arquivos, símbolos, chamadas, dependências e nós da árvore.
- [x] Cruzar histórico Git com nós, funções e relações já cadastrados na Árvore; recuperar contexto conectado sob demanda. **Código presente; validação de comportamento pendente.**
- [x] Indexar declarações e referências de chamadas Rust e localizar chamadores por nome. **Código presente; CI e comportamento pendentes.**
- [x] Relacionar hunks do último diff Git com declarações Rust indexadas. Código presente; validação CI pendente.
- Evoluir para histórico de símbolos entre commits, remoções e resolução semântica de chamadas.
- Registrar origem, data, método e confiança de cada informação automática ou manual.

A árvore e o grafo continuam sendo duas visualizações da mesma rede de conhecimento, não dois sistemas concorrentes.

## Prioridade 3 — Memória, tarefas e proveniência

- Definir IDs estáveis e contratos entre bancos SQLite.
- Manter bancos especializados somente quando isolamento ou desempenho justificarem.
- Criar Handoff para retomar tarefas entre modelos: objetivo, estado, passos, decisões, arquivos, pendências e evidências.
- Registrar operações, diffs, backups, validações e resultados.
- Criar migrações e backup/restauração antes de substituir estruturas existentes.
- Distinguir fatos observados, interpretações de IA, decisões humanas, hipóteses e divergências.
- Preservar histórico de mudanças sem converter automaticamente interpretações em fatos.

## Prioridade 4 — Execução verificável e QA

- Separar proposta, aprovação, aplicação, compilação, testes e QA.
- Mostrar diff antes de operações de risco e permitir aceitar, rejeitar e reverter.
- Orquestrar verificações determinísticas em Rust; o modelo planeja e interpreta, o Grifo executa e coleta evidências.
- Só declarar sucesso quando houver evidência compatível com a tarefa.
- Criar relatórios de QA com critérios, verificações executadas, falhas e limitações.

## Prioridade 5 — Especialização e integrações

- Mascarados: personas de prompt econômicas para Analista, Implementador e Revisor/QA.
- Professores: módulos de software especializados, com ferramentas, responsabilidades e processos próprios.
- Grifo Bridge para VS Code/VSCodium.
- Servidor MCP para expor ferramentas do Grifo a outros clientes.

Não construir uma estrutura grande de agentes antes de estabilizar o núcleo, o workspace e a memória. Especialização deve significar competência real, não apenas nomes ou prompts diferentes.

## Prioridade 9 — Task Intelligence e liberdade da IA externa

- [x] Adicionar modo de chat **Liberdade da IA**, mantendo as permissões de ferramentas sob controle do Grifo.
- [x] Separar modo orientado pelo Grifo e modo livre no contrato do runner.
- [x] Ampliar os limites de contexto, saída, rodadas de ferramentas e resultados no modo livre, respeitando limites reais do provedor/runtime.
- [ ] Preservar recursos nativos de cada provedor (tool calling, raciocínio estendido, cache, multimodalidade e limites reais) em vez de achatar todos os modelos em um protocolo genérico.
- [x] Persistir TaskSpec inicial com objetivo, modo, escopo, não-objetivos e critérios; API e Task Packet básicos.
- [x] Adicionar ciclo de estados explícito e histórico auditável de transições da tarefa. **Atualização manual via API/comando e automática pelo Sentinela nas missões vinculadas.**
- [x] Associar o pacote de tarefa à missão do Sentinela e sincronizar estados de execução/falha/interrupção. **Conclusão final continua dependendo de revisão humana.**
- [ ] Implementar Context Builder que recupere somente conhecimento relevante com proveniência e hashes.
- [x] Criar Task Packet básico e comandos `/tarefa`, `/tarefas` e `/status-tarefa`; o pacote já é entregue ao modelo ao usar `/tarefa`.
- [ ] Exibir prévia editável do Task Packet antes do despacho.
- [x] Registrar arquivos alterados por ferramentas observadas, hashes antes/depois e pré-verificação de integridade na retomada.
- [x] Criar handoffs versionados e comando `/continuar <id>`.
- [ ] Associar cada artefato aos critérios de aceitação e recuperar contexto adicional da Árvore, Git e índice de símbolos.

A especificação está em [docs/TASK-INTELLIGENCE.md](docs/TASK-INTELLIGENCE.md). O modo livre não dá acesso fora das ferramentas autorizadas e não convoca provedores pagos alternativos automaticamente.

## Critérios permanentes de evolução

- Eficácia antes de complexidade.
- Eficiência sem sacrificar correção.
- Implementações simples e robustas coexistem.
- Compatibilidade com modelos locais e remotos.
- Migração segura e preservação do conhecimento útil.
- Nenhuma alegação de validação sem evidência.
- Escolher ferramentas e dependências pela adequação ao problema, sem rejeição automática de módulos de terceiros.
- Democratizar a capacidade de criar com modelos gratuitos, pagos e locais, respeitando os limites e a escolha do usuário.
- Preservar a intenção original do projeto e pedir decisão humana diante de divergências relevantes não resolvidas.

## Prioridade 6 — Orquestração multi-provedor

Primeira camada de seleção global implementada: painel no Modo Grifo, IA principal persistida no SQLite e alternativas opcionais cadastradas sem execução em segundo plano. Ver [docs/ORQUESTRADOR-LEVE.md](docs/ORQUESTRADOR-LEVE.md). O chat principal já respeita a IA principal; a convocação automática de alternativas e a migração dos demais módulos continuam pendentes.

A arquitetura completa está em docs/PROVIDER-ORCHESTRATION.md.

- [x] Definir contratos internos para tipo de provedor, nível de acesso, capacidades, saúde, requisitos de tarefa e política de roteamento.
- [x] Implementar ranking determinístico inicial com política gratuita-primeiro e testes unitários.
- [x] Persistir múltiplas conexões e modelos sem quebrar grifo-config.json legado.
- [x] Isolar credenciais em arquivo local protegido e ignorado pelo Git.
- [x] Expor API CRUD de conexões sem devolver chaves ao navegador.
- [ ] Implementar adaptadores e testes HTTP simulados para APIs próprias, agregadores e backends locais.
- [ ] Criar catálogo de modelos com capacidades verificadas e origem dos dados.
- [ ] Integrar catálogo ao runner e às análises de llm.rs, preservando sessão e contexto.
- [ ] Implementar fallback classificado, sem repetir operações com efeitos colaterais.
- [ ] Registrar saúde, latência, uso, cotas e custos conhecidos.
- [x] Criar painel inicial de seleção global: IA principal e lista de alternativas opcionais. **Painel e persistência implementados; testes de integração pendentes.**
- [ ] Evoluir o painel para edição completa de conexões, modelos e política de seleção.
- [ ] Evoluir o roteador para seleção por tarefa, capacidade, custo, disponibilidade, privacidade e recursos locais. **A seleção explícita da IA principal já está integrada ao chat; alternativas ainda não são convocadas.**

Política atual: conexões locais são priorizadas; conexões remotas só entram no roteamento automático quando explicitamente marcadas como gratuitas. Custos e capacidades desconhecidos não podem ser tratados como gratuitos ou suportados. Serviços pagos podem ser habilitados conforme decisão explícita do usuário. A política atual ainda não é um roteador adaptativo completo.

## Prioridade 7 — Arquitetura modular e execução concorrente

A decisão arquitetural está documentada em [docs/ARQUITETURA-MODULAR.md](docs/ARQUITETURA-MODULAR.md). O núcleo será um orquestrador leve; tarefas especializadas serão executadas por módulos independentes, com contratos tipados, fila limitada, dependências, cancelamento, retomada e evidências.

- [x] Definir separação entre core, domain, modules, storage, api e telemetry.
- [x] Definir política de concorrência adaptada a hardware modesto e escrita SQLite controlada.
- [x] Definir plano de adoção gradual de Tree-sitter, syn, petgraph, notify, FTS5, tracing e ferramentas de contratos.
- [ ] Estabilizar e validar os PRs multi-provedor antes de empilhar a migração estrutural.
- [ ] Extrair camada storage/sqlite e separar handlers HTTP do acesso a dados.
- [ ] Implementar scheduler de tarefas com limites por classe de recurso.
- [x] Persistir payloads, estados, resultados e evidências; recuperar tarefas pendentes na inicialização. **Implementação presente; validação CI pendente.**
- [ ] Migrar indexação, Git, relações, contexto e validação para módulos especializados.
- [ ] Medir memória, CPU, latência e concorrência antes/depois.

As bibliotecas não devem ser adicionadas sem uma funcionalidade que as utilize, mas também não devem ser rejeitadas por serem externas ou aumentarem o número de dependências. Cada peça entra quando houver benefício concreto, contrato, avaliação de licença/segurança e testes.

### Executor inicial

A primeira versão executável e suas limitações estão descritas em [docs/EXECUTOR-TAREFAS.md](docs/EXECUTOR-TAREFAS.md). O handler workspace.inventory é a primeira tarefa especializada. A persistência inicial está em `GrifoAgente/tasks.sqlite3`; dependências DAG, cancelamento, deduplicação e demais trabalhadores continuam pendentes.

## Prioridade 8 — Intenção humana, divergências e orquestração eficaz

Decisões detalhadas e critérios estão em [docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md](docs/ORQUESTRACAO-MEMORIA-E-DEMOCRATIZACAO.md).

- [ ] Persistir requisitos, objetivos, restrições e decisões humanas com escopo de projeto e proveniência.
- [ ] Recuperar decisões relevantes antes de planejar ou executar tarefas relacionadas.
- [ ] Criar registros de divergência entre modelos, vinculados às evidências e versões analisadas.
- [ ] Executar verificações determinísticas e solicitar análises adicionais antes de pedir decisão humana.
- [ ] Quando a divergência relevante permanecer, pausar a parte dependente e solicitar decisão do usuário; permitir progresso apenas em tarefas independentes.
- [ ] Implementar eventos de evolução do projeto a partir de Git, filesystem, indexadores e resultados de testes.
- [ ] Criar catálogo de ferramentas com capacidades, custos conhecidos, permissões, privacidade, requisitos online/offline e efeitos colaterais.
- [ ] Fazer o orquestrador escolher operações locais antes de gastar tokens em tarefas determinísticas.
- [ ] Permitir composição avaliada de ferramentas, bibliotecas e módulos internos ou de terceiros.
- [ ] Exibir a justificativa da seleção e registrar ferramentas/modelos usados, evidências, custos conhecidos e limitações.

### Critérios de aceite desta prioridade

- O Grifo nunca confunde consenso de modelos com prova.
- Nenhuma decisão humana explícita é sobrescrita por uma interpretação automática.
- O usuário é consultado antes de uma escolha não resolvida que possa alterar a intenção do projeto.
- Ferramentas offline são usadas quando resolvem a tarefa com segurança e evitam chamadas desnecessárias a modelos.
- Modelos locais, gratuitos e pagos podem participar conforme capacidade e permissão.
- Dependências de terceiros são avaliadas por utilidade, segurança, licença, compatibilidade e manutenção.
- A memória mostra o que mudou, como foi observado e o que ainda é interpretação.

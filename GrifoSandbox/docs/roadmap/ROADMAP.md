# Grifo Sandbox — Roadmap

**Estado:** runtime mínimo em evolução; integração inicial entre Process Manager e cgroups v2 implementada; isolamento de contêiner ainda não implementado.

## Etapa 0 — Contratos e modelo de ameaça
- [ ] Definir API e ciclo de vida dos ambientes.
- [x] Documentar limites de segurança do Process Manager atual.
- [ ] Definir semântica da pilha LIFO e concorrência.
- [ ] Documentar dependências do Linux e permissões necessárias.

## Etapa 1 — Runtime mínimo
- [x] Core e ciclo de vida inicial.
- [x] Criação e encerramento de processos filhos.
- [x] Captura separada de stdout e stderr.
- [x] Retorno de código de saída e sinal.
- [x] Timeout opcional por execução.
- [x] Limite opcional de captura por fluxo.
- [x] Grupo de processos próprio e tentativa de encerramento do grupo no timeout.
- [x] Compilar com C11 estrito e executar a suíte em Ubuntu via GitHub Actions; registrar o resultado do workflow.
- [ ] Revisar comportamento de descendentes que escapem do grupo de processos.

## Etapa 2 — Isolamento
- [x] API inicial para mount, network, IPC e UTS namespaces no processo filho.
- [x] User Namespace Manager inicial e mapeamento UID/GID por handshake pai/filho.
- [x] Ordem inicial: cgroup attach, criação do user namespace, mapeamento UID/GID pelo pai e entrada nos namespaces adicionais.
- [x] Adicionar teste de integração do user namespace com preflight e `SKIP` explícito quando o host negar a criação.\n- [x] Confirmar o caminho de sucesso em runner Ubuntu do GitHub Actions: criação, mapeamento UID/GID e `exec` dentro do user namespace.\n- [ ] Ampliar a matriz de distribuições, kernels e políticas de user namespaces.
- [ ] PID namespace com init/reaper interno.
- [ ] Filesystem Manager: validação e preparação segura do rootfs.
- [ ] Filesystem Manager: plano declarativo de mounts controlados.
- [ ] Filesystem Manager: pivot_root, desmontagem da raiz antiga e rollback.
- [ ] API inicial para limites de memória e CPU via cgroups v2 em hierarquia delegada.
- [x] Leitura inicial de métricas de memória, CPU e eventos OOM.
- [x] Associação do processo ao cgroup antes de exec, por handshake pai/filho.
- [ ] Testes de integração dos limites em cgroup v2 delegado.
- [ ] Redução de privilégios e capacidades.
- [ ] Política seccomp.
- [ ] Testes negativos de isolamento e acesso ao hospedeiro.
- [ ] Testes de integração dos namespaces com permissões controladas.

## Etapa 3 — API e ambientes persistentes
- [ ] API local autenticada/autorizada.
- [ ] Ambientes que sobrevivem entre chamadas.
- [ ] Filesystem temporário com limites.
- [ ] Gestão de ciclo de vida e limpeza após falhas.

## Etapa 4 — SQLite próprio
- [ ] Schema e migrações documentados.
- [ ] Pilha LIFO transacional.
- [ ] Registro de operações e resultados.
- [ ] Testes de concorrência e recuperação.

## Etapa 5 — Compartilhamento
- [ ] Identidade de clientes.
- [ ] Permissões de leitura, execução e escrita.
- [ ] Proteção contra conflitos de edição.
- [ ] Auditoria por cliente e ambiente.

## Etapa 6 — Ambientes de desenvolvimento
- [ ] Ambientes reproduzíveis para C, C++, Rust e outras linguagens.
- [ ] Ferramentas e versões declaradas por ambiente.
- [ ] Cache configurável.
- [ ] Não exigir compiladores no hospedeiro para compilar dentro dos ambientes.

## Etapas futuras
- [ ] Snapshots e restauração.
- [ ] Ambientes paralelos.
- [ ] Integrações com clientes externos.
- [ ] Avaliação de virtualização para workloads de alto risco.

## Critério de conclusão

Uma etapa só poderá ser marcada como concluída quando houver implementação, testes apropriados e evidências documentadas. Planejamento não equivale a implementação. A integração está implementada no código, mas ainda depende de compilação, testes unitários e teste de integração em cgroup delegado.

Consulte [Filesystem Manager](../modules/FILESYSTEM_MANAGER.md) para o contrato arquitetural do rootfs e do plano de montagens. Esse documento é uma especificação; não representa implementação funcional.

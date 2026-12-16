# Grifo Sandbox — Roadmap

**Estado:** runtime mínimo em evolução; integração inicial com cgroups v2; user namespace validado no CI Ubuntu; isolamento completo de contêiner ainda não implementado.

## Etapa 0 — Contratos e modelo de ameaça
- [ ] Definir API e ciclo de vida dos ambientes.
- [x] Documentar limites de segurança do Process Manager.
- [ ] Definir semântica da pilha LIFO e concorrência.
- [ ] Documentar dependências do Linux e permissões necessárias.

## Etapa 1 — Runtime mínimo
- [x] Core e ciclo de vida inicial.
- [x] Criação e encerramento de processos filhos.
- [x] Captura separada de stdout e stderr.
- [x] Retorno de código de saída e sinal.
- [x] Timeout opcional e limite de captura por fluxo.
- [x] Grupo de processos próprio e encerramento no timeout.
- [x] Fechamento de descritores herdados do host antes de exec (FD Manager inicial).
- [x] CI Ubuntu com C11 estrito e suíte automatizada.
- [ ] Revisar descendentes que escapem do grupo de processos.

## Etapa 2 — Isolamento
- [x] Namespaces mount, network, IPC e UTS.
- [x] User Namespace Manager e mapeamento UID/GID por handshake.
- [x] Teste de integração com preflight e SKIP explícito quando o host negar user namespaces.
- [x] Caminho de sucesso de criação, mapeamento e exec confirmado no CI Ubuntu.
- [ ] Ampliar matriz de distribuições, kernels e políticas.
- [x] Núcleo inicial do PID Manager: supervisor/subreaper, encaminhamento de sinais e recolhimento de filhos (ainda sem PID namespace).
- [x] Criar PID namespace e integrar o PID 1 ao Process Manager (ver [Process Hive](../modules/PROCESS_HIVE.md)).
- [ ] Montar `/proc` dentro do PID/mount namespace e testar isolamento entre colmeias.
- [x] Contrato C11 e validação lexical do Filesystem Manager.
- [x] Abertura do rootfs por descritores sem seguir symlinks no caminho.
- [ ] Resolver origens e destinos de mounts por descritores.
- [x] Implementação inicial de bind mounts read-only por padrão, read-write explícito e tmpfs limitado, com rollback em falhas.
- [x] Implementação inicial de `pivot_root` e desmontagem da raiz antiga.
- [ ] Testes privilegiados de pivot, rollback, mount escape e acesso ao host.
- [x] Integração inicial do filesystem com Process Manager; associação ao cgroup e mapeamento de user namespace ocorrem antes da preparação do filesystem e do exec.
- [ ] Limites de CPU/memória testados em cgroup v2 delegado.
- [x] Primeira redução de capabilities, no_new_privs e seccomp denylist opt-in.
- [x] Ampliar denylist seccomp para APIs modernas de montagem, io_uring, userfaultfd, perf e acesso a processos.
- [x] Verificar CapAmb=0 no teste de remoção de capabilities.
- [x] Perfil seccomp allowlist mínimo experimental (ELF dinâmico básico) com política default-deny e teste de /bin/true.
- [x] Profile Manager inicial: resolução de CUSTOM/MINIMAL e recusa segura dos perfis ainda não implementados.
- [ ] Perfis allowlist próprios para shell, compilação, rede e workloads reais; matriz de compatibilidade.
- [ ] Endurecer a fase pré-exec e auditar descritores temporários herdados durante a preparação.
- [ ] Testes negativos de isolamento e acesso ao host.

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
- [ ] Não exigir compiladores no host para compilar dentro dos ambientes.

## Etapa 7 — Distribution Manager
- [x] Definir Linux x86_64 como primeira plataforma de referência.
- [ ] Definir estrutura local das distribuições Rust, Python e GCC para Linux x86_64.
- [ ] Definir contrato e responsabilidades do Distribution Manager.
- [ ] Escolher estratégia ZIP segura e documentar dependências.
- [ ] Definir schema SQLite para catálogo, versões, caminhos, backups e operações.
- [ ] Implementar cadastro e consulta de distribuições.
- [ ] Implementar verificação de integridade dos backups.
- [ ] Implementar preparação e restauração segura do ambiente de trabalho.
- [ ] Garantir que restauração não afete arquivos dos projetos do usuário.
- [ ] Integrar com Filesystem Manager e Process Manager por contratos explícitos.
- [ ] Testar cada distribuição por plataforma, arquitetura e versão.

## Etapa 8 — Dependency Manager

**Progresso parcial:** API C11 inicial, catálogo SQLite, scanner ELF64 x86_64, sondagem de presença, resolução direta inicial de SONAMEs e árvore transitiva inicial persistida foram adicionados. O schema atual usa `user_version=2`; ainda não há política completa de migração para futuras versões. A compilação C11 estrita e a suíte completa passaram no GitHub Actions Ubuntu (run 49841204300). Permanecem abertas as capacidades não implementadas; o scanner atual retorna UNKNOWN e não libera execução.
- [x] Definir modelo híbrido de declaração e descoberta.
- [x] Definir categorias INTERNAL, HOST e OPTIONAL e escopos de requisitos.
- [x] Definir estados de evidência e resultados READY, MISSING, INCOMPATIBLE, NEEDS_ACTION e UNKNOWN.
- [x] Definir responsabilidades de Scanner, Catalog, Compatibility Checker, Resolver e Validator.
- [x] Definir arquitetura de provedores e autorização explícita para alterações no host.
- [x] Documentar contrato de integração com Core, Distribution Manager, Filesystem Manager e Process Manager.
- [x] Documentar modelo lógico inicial do catálogo SQLite.
- [ ] Implementar schema SQLite, chaves estrangeiras e migrações.
- [ ] Implementar estruturas C11 de requisitos, evidências e relatórios.
- [x] Implementar ingestão inicial de declarações e catálogo transacional.
- [x] Implementar scanner ELF64 x86_64 inicial sem executar o artefato analisado.
- [x] Implementar sondagem conservadora de presença de requisitos HOST em caminhos absolutos e diretórios x86_64 convencionais (sem validação de ABI).
- [x] Extrair e persistir metadados ELF DT_RPATH/DT_RUNPATH e expansão inicial de $ORIGIN.
- [x] Usar RPATH/RUNPATH na resolução inicial da árvore, com precedência parcial documentada e teste de RUNPATH.
- [ ] Implementar herança de RPATH e reproduzir integralmente a ordem do dynamic loader.
- [ ] Implementar resolução completa de bibliotecas, loader, arquitetura e ABI.
- [ ] Implementar verificações de recursos do sistema e permissões.
- [ ] Implementar interface de provedores e consultas ao host sem alterações implícitas.
- [ ] Implementar autorização explícita para ações que alterem o host.
- [ ] Integrar gate READY no Core antes do Process Manager.
- [ ] Integrar requisitos das distribuições Rust, Python e GCC.
- [ ] Testar estados negativos, conflitos, dependências opcionais e compartilhadas.
- [ ] Validar cenário AppImage/FUSE em hosts compatíveis.

## Etapas futuras
- [ ] Snapshots e restauração.
- [ ] Ambientes paralelos.
- [ ] Integrações com clientes externos.
- [ ] Avaliação de virtualização para workloads de alto risco.

## Critério de conclusão

Uma etapa só poderá ser marcada como concluída quando houver implementação, testes apropriados e evidências documentadas. O user namespace passou no CI Ubuntu, mas ainda requer validação no ambiente-alvo e em mais kernels/políticas. A integração positiva com cgroup v2 delegado também permanece pendente. Abertura de um diretório por descritor não equivale a isolamento de filesystem.

Consulte [Filesystem Manager](../modules/FILESYSTEM_MANAGER.md) para o estado real da preparação do rootfs e [Distribution Manager](../modules/DISTRIBUTION_MANAGER.md) para a proposta de ambientes restauráveis e [Dependency Manager](../modules/DEPENDENCY_MANAGER.md) para o contrato de verificação e resolução de dependências.

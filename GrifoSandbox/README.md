# Grifo Sandbox

**Estado:** runtime C11 em evolução. Core, Process Manager, Resource Manager, Namespace Manager e User Namespace Manager iniciais implementados. O user namespace, o mapeamento UID/GID e a execução foram validados no CI Ubuntu. O PID namespace já possui integração inicial com PID 1 supervisor/reaper, montagem opcional de procfs e testes de integração cuja execução privilegiada depende das permissões do host. O Filesystem Manager valida planos, abre rootfs, resolve/cria diretórios e abre origens bind por descritores; aplica bind/tmpfs e integra uma primeira troca de raiz via `pivot_root`; testes privilegiados e demais camadas de isolamento ainda pendentes. Não há isolamento completo de contêiner.

O Grifo Sandbox é um projeto autocontido de execução controlada para IAs e aplicações. Poderá ser usado pelo Grifo Agent, MuseCpp e projetos independentes.

## Independência

Esta pasta está dentro do repositório Grifo Agent por conveniência inicial, mas deve permanecer autocontida para futura extração. Código, módulos, dependências, configurações, bancos de dados, testes e documentação específicos devem ficar dentro de `GrifoSandbox/`.

## Modelo de armazenamento

O Sandbox usa diretórios reais para rootfs, sessões, temporários e volumes persistentes. O SQLite guarda metadados, configurações, estado, pilha LIFO e auditoria; não substitui o filesystem. Os caminhos são configuráveis e imagens rootfs grandes não devem ser versionadas no Git. O rootfs é preparado explicitamente, sem downloads ou instalações implícitas.

O modelo proposto pelo **Distribution Manager** acrescenta distribuições artificiais locais, compostas por arquivos de ferramentas já presentes dentro do Sandbox. Cada distribuição terá um diretório de trabalho e um backup ZIP limpo e independente por versão. O SQLite catalogará os caminhos, versões, plataforma, arquitetura e integridade dos backups. Essa funcionalidade ainda não está implementada; consulte [Distribution Manager](docs/modules/DISTRIBUTION_MANAGER.md).

O **Dependency Manager** terá responsabilidade transversal: combinar dependências declaradas e descobertas, registrar evidências, verificar compatibilidade e coordenar provedores de resolução. A primeira base em C11 já inclui catálogo SQLite, registro de requisitos declarados e scanner inicial de metadados ELF64 x86_64. Um Compatibility Checker inicial verifica a presença de requisitos HOST obrigatórios. Um Library Resolver inicial procura SONAMEs em diretórios x86_64 convencionais e diretórios extras explícitos, validando o formato ELF64 little-endian x86_64 ET_DYN. Uma Dependency Tree inicial percorre `DT_NEEDED` recursivamente, deduplica caminhos compartilhados, detecta ciclos e persiste nós/arestas no SQLite, com limites de 4096 nós e 64 níveis. Essas sondagens não comprovam ABI, versões de símbolos nem a ordem real do loader; por isso, permanecem conservadoras e nunca retornam READY. Provedores e gate integrado ao Core ainda não estão implementados. O scanner retorna UNKNOWN deliberadamente enquanto não houver resolução suficiente. Consulte [Dependency Manager](docs/modules/DEPENDENCY_MANAGER.md).

## Direção técnica

- Runtime principal em C11; Python apenas como ferramenta auxiliar opcional.
- Organização modular inspirada no Cargo, adaptada ao ecossistema C.
- API independente da linguagem do cliente.
- Execução de processos com captura separada de stdout/stderr, timeout e limite de saída.
- Resource Manager para cgroups v2 em hierarquia previamente delegada.
- Namespace Manager para mount, network, IPC e UTS.
- User Namespace Manager com mapeamento UID/GID pelo pai antes de liberar o filho.
- Security Manager inicial opt-in: no_new_privs, remoção de capabilities, seccomp denylist ampliado e allowlist mínimo experimental para ELF dinâmico simples.
- FD Manager inicial: fecha descritores herdados acima de stderr antes de exec, usando close_range com fallback por RLIMIT_NOFILE.
- Filesystem Manager parcial: validação e resolução por descritores; bind mounts read-only por padrão, read-write explícito e tmpfs limitado com rollback inicial. `gs_process_run_with_filesystem()` integra a preparação dos mounts e cwd no filho antes de exec; `pivot_root` e desmontagem da raiz antiga possuem implementação inicial, ainda sem validação privilegiada abrangente.
- SQLite próprio planejado para estado e pilha LIFO; bancos específicos de Distribution Manager e Dependency Manager também estão apenas em proposta.
- Compartilhamento de ambiente entre IAs com permissões e auditoria.

## Estrutura atual

```text
GrifoSandbox/
├── Makefile
├── include/grifo_sandbox/
│   ├── core.h
│   ├── fd_manager.h
│   ├── security.h
│   ├── process.h
│   ├── resource.h
│   ├── namespace.h
│   ├── user_namespace.h
│   ├── filesystem.h
│   └── dependency.h
├── src/
│   ├── core/runtime.c
│   └── runtime/
│       ├── process.c
│       ├── resource.c
│       ├── namespace.c
│       ├── user_namespace.c
│       ├── filesystem.c
│       ├── fd_manager.c
│       ├── security.c
│       └── dependency.c
├── Database/                 # Catálogos SQLite criados em runtime (não versionados)
├── tests/
│   ├── test_core.c
│   ├── test_process.c
│   ├── test_resource.c
│   ├── test_namespace.c
│   ├── test_user_namespace.c
│   ├── test_user_namespace_integration.c
│   ├── test_filesystem.c
│   └── test_dependency.c
└── docs/
    ├── architecture/
    ├── modules/
    └── roadmap/
```

A estrutura de `Distributions/` e o banco `Database/distributions.sqlite` são propostas documentadas, ainda não fazem parte da estrutura implementada acima.

## Compilar e testar

Requer compilador C11, Make e cabeçalhos de desenvolvimento do SQLite 3 (por exemplo, libsqlite3-dev no Ubuntu):

```sh
make clean all
make test
make clean
```

O CI usa `-std=c11 -Wall -Wextra -Wpedantic -Werror`. O teste de integração do user namespace detecta quando a política do host impede `CLONE_NEWUSER` e informa SKIP; no runner Ubuntu documentado, o caminho de criação, mapeamento e execução passou.

## Estado de implementação

Implementado:
- Core e ciclo de vida mínimo.
- Process Manager com execução direta via `execvp`, captura de saída, timeout, truncamento, limpeza de descritores e integração opt-in com Security Manager.
- Resource Manager inicial para cgroups v2 e associação do processo antes de exec.
- Namespaces mount, network, IPC e UTS.
- User namespace com handshake e mapas UID/GID configurados pelo pai.
- Validação de configuração do Filesystem Manager.
- Abertura de rootfs e origens bind por descritores, sem seguir symlinks nos componentes.
- Resolução e criação de diretórios relativos à raiz por descritores.
- Aplicação inicial de bind mounts e tmpfs em mount namespace privado.
- Integração inicial do Filesystem Manager ao Process Manager, com gate antes de exec e cwd relativo ao rootfs.
- FD Manager com teste de não-herança de descritor aberto no host.
- Dependency Manager inicial: catálogo SQLite versionado por user_version, registro transacional de requisitos declarados, scanner ELF64 little-endian x86_64 para PT_INTERP e DT_NEEDED, sondagem conservadora de presença de requisitos HOST e resolução direta inicial de SONAMEs para candidatos ELF64 x86_64 ET_DYN e árvore transitiva inicial persistida em SQLite, além da extração e persistência inicial de DT_RPATH/DT_RUNPATH e expansão de $ORIGIN, sem executar ou carregar os artefatos. O Compatibility Checker não comprova ABI e nunca retorna READY.
- Testes automatizados e CI Ubuntu.

Ainda não implementado ou validado:
- Testes privilegiados abrangentes de `pivot_root`, desmontagem, rollback e acesso ao host.
- Isolamento efetivo do filesystem.
- Validação privilegiada abrangente de PID namespace, procfs, `pivot_root`, encerramento por `cgroup.kill` e morte inesperada do PID 1; perfil seccomp allowlist e endurecimento adicional.
- SQLite, pilha LIFO, persistência e API para clientes.
- Compartilhamento multi-IA e permissões.
- Teste positivo de cgroup v2 delegado e matriz ampla de kernels/políticas.
- Validação local no ambiente-alvo do usuário.
- Distribution Manager, distribuições Rust/Python/GCC, backups ZIP e catálogo SQLite.
- Dependency Manager: catálogo SQLite inicial, declarações e scanner ELF64 x86_64 adicionados e validados no CI Ubuntu. Resolução inicial de SONAMEs usando RPATH/RUNPATH já implementada e coberta por teste de RUNPATH; herança de RPATH e ordem completa do loader, versões de símbolos e ABI, provedores, autorização de alterações do host, gate pré-execução e integração AppImage/FUSE ainda pendentes.

A abertura e resolução de diretórios por descritores não equivale a isolamento de filesystem. Não executar código não confiável até que as camadas de isolamento restantes sejam implementadas e testadas.

Consulte [FD Manager](docs/modules/FD_MANAGER.md), [Core](docs/modules/CORE.md), [Process Manager](docs/modules/PROCESS_MANAGER.md), [Execution Control](docs/modules/EXECUTION_CONTROL.md), [Resource Manager](docs/modules/RESOURCE_MANAGER.md), [Namespace Manager](docs/modules/NAMESPACE_MANAGER.md), [User Namespace Manager](docs/modules/USER_NAMESPACE_MANAGER.md), [Filesystem Manager](docs/modules/FILESYSTEM_MANAGER.md), [Distribution Manager](docs/modules/DISTRIBUTION_MANAGER.md), [Dependency Manager](docs/modules/DEPENDENCY_MANAGER.md) e [Roadmap](docs/roadmap/ROADMAP.md).

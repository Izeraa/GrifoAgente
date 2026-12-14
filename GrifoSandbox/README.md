# Grifo Sandbox

**Estado:** Core, Process Manager, Resource Manager cgroups v2, Namespace Manager e User Namespace Manager iniciais implementados; user namespace, mapeamento UID/GID e execução foram validados em CI Ubuntu. Filesystem Manager possui contrato C11 e validação lexical de planos, mas ainda não monta nem troca rootfs. Isolamento completo de contêiner ainda não implementado.

O Grifo Sandbox é um projeto autocontido de execução controlada e, futuramente, isolada de ambientes e comandos para IAs e aplicações. Ele poderá ser utilizado pelo Grifo Agent, MuseCpp e projetos independentes.

## Independência

Esta pasta foi criada dentro do repositório Grifo Agent por conveniência inicial. Ela deverá permanecer autocontida para permitir sua futura extração para um repositório Git próprio.

Código, módulos, dependências, configurações, bancos de dados, testes e documentação específicos do Sandbox devem permanecer dentro de `GrifoSandbox/`. Não criar dependências obrigatórias em arquivos ou módulos externos ao diretório.

## Direção técnica

- Runtime principal em C11.
- Organização inspirada na separação de responsabilidades do Cargo, adaptada ao ecossistema C.
- API independente da linguagem usada pelo cliente.
- Integração planejada com recursos Linux, incluindo namespaces e cgroups.
- Filesystem temporário e ambientes persistentes durante a sessão.
- Execução de comandos com captura de stdout, stderr e código de saída.
- Controle inicial de timeout e limite de saída por fluxo.
- Resource Manager para cgroups v2 em hierarquia previamente delegada.
- Handshake pai/filho para associar o processo ao cgroup antes de executar o comando.
- Namespace Manager para mount, network, IPC e UTS namespaces.
- User Namespace Manager inicial com criação no filho e mapeamento UID/GID pelo pai antes de liberar a execução.
- Entrada nos namespaces adicionais no processo filho antes de `exec`; mount propagation alterada para private.
- Filesystem Manager parcial: contrato C11 e validação lexical de rootfs/plano de mounts; resolução segura, mounts e `pivot_root` ainda não implementados.
- SQLite próprio para estado e pilha de execução LIFO, a ser implementado após definição do contrato.
- Compartilhamento controlado de um ambiente entre IAs do mesmo projeto.
- Segurança, limites de recursos e rastreabilidade desde o início.

Python poderá ser usado em ferramentas auxiliares quando trouxer vantagem, sem ser dependência obrigatória do runtime.

## Estrutura atual

```text
GrifoSandbox/
├── Makefile
├── .gitignore
├── include/
│   └── grifo_sandbox/
│       ├── core.h
│       ├── process.h
│       ├── resource.h
│       ├── namespace.h
│       └── user_namespace.h
├── src/
│   ├── core/
│   │   └── runtime.c
│   └── runtime/
│       ├── process.c
│       ├── resource.c
│       ├── namespace.c
│       └── user_namespace.c
├── tests/
│   ├── test_core.c
│   ├── test_process.c
│   ├── test_resource.c
│   ├── test_namespace.c
│   └── test_user_namespace.c
├── build/                 # gerado localmente; ignorado pelo Git
└── docs/
    ├── architecture/
    ├── modules/
    │   ├── CORE.md
    │   ├── PROCESS_MANAGER.md
    │   ├── EXECUTION_CONTROL.md
    │   ├── RESOURCE_MANAGER.md
    │   ├── NAMESPACE_MANAGER.md
    │   └── FILESYSTEM_MANAGER.md  # especificação; não implementado
    └── roadmap/
```

Os diretórios de módulos futuros serão criados quando houver implementação correspondente. Não manter diretórios vazios apenas para antecipar uma árvore extensa.

## Compilar e testar

Requer um compilador C compatível com C11 e Make:

```sh
make
make test
make clean
```

O Core fornece o ciclo de vida básico do runtime. O Process Manager executa processos filhos de forma síncrona, captura stdout/stderr e aplica limites opcionais de tempo e saída. O Resource Manager administra grupos cgroups v2 em uma hierarquia previamente delegada. Namespace Manager prepara namespaces Linux selecionados no processo filho. User Namespace Manager cria um user namespace e usa um handshake pai/filho para configurar `uid_map` e `gid_map` antes da execução. `gs_process_run_with_user_namespace` combina esse fluxo com namespaces adicionais e associação opcional ao cgroup.

## Exemplo conceitual da API integrada

```c
gs_resource_group_t group = GS_RESOURCE_GROUP_INIT;
gs_resource_limits_t limits = {
    .memory_max_bytes = 256ULL * 1024 * 1024,
    .cpu_quota_us = 50000,
    .cpu_period_us = 100000
};
gs_process_spec_t spec = { argv, NULL, 10000, 1024 * 1024 };
gs_namespace_config_t ns = { .flags = GS_NAMESPACE_MOUNT | GS_NAMESPACE_NETWORK };
gs_user_namespace_config_t user_ns = {
    .uid_inside = 0, .uid_outside = (uint32_t)geteuid(), .uid_count = 1,
    .gid_inside = 0, .gid_outside = (uint32_t)getegid(), .gid_count = 1
};
gs_process_result_t result = {0};

/* Criar o grupo e aplicar limites antes da execução. */
gs_resource_group_create(delegated_root, "job_001", &group);
gs_resource_group_set_limits(&group, &limits);

/* O comando só executa depois da associação ao cgroup. */
gs_process_run_with_user_namespace(&spec, &group, &ns, &user_ns, &result);

gs_process_result_free(&result);
gs_resource_group_destroy(&group);
```

O exemplo é ilustrativo e pressupõe os headers `<stdint.h>` e `<unistd.h>`. Código real deve verificar o retorno de cada chamada e tratar falhas antes de prosseguir.

## Estado e evidências

Implementado:
- API pública inicial do Core e ciclo de vida mínimo em C11.
- Process Manager com execução direta via `execvp`, captura separada de stdout/stderr e resultado de processo.
- Grupo de processos próprio por execução.
- Timeout opcional e encerramento do grupo ao expirar.
- Limite opcional de captura por fluxo, com descarte controlado do excedente.
- Resource Manager inicial para cgroups v2: criação de grupo, configuração de `memory.max` e `cpu.max`, associação manual de PID e leitura inicial de métricas.
- API integrada que mantém o filho bloqueado, associa seu PID ao cgroup e só então libera a execução.
- Namespace Manager para mount, network, IPC e UTS namespaces, com entrada no filho antes de `exec`.
- Testes automatizados para Core, Process Manager, Resource Manager (validação de argumentos), Namespace Manager, User Namespace Manager e Filesystem Manager (validação lexical do plano).\n- Teste de integração real do user namespace no CI Ubuntu: criação, mapeamento UID/GID e execução de `id -u` com resultado `0`.\n- CI permanente em `.github/workflows/grifo-sandbox.yml`, com compilação C11 estrita e execução de `make test`.

Ainda não implementado ou validado:
- Filesystem Manager operacional: ainda não há resolução segura de caminhos, criação/preparação de rootfs, bind mounts, tmpfs, `pivot_root` ou rollback.
- Matriz de integração do user namespace em diferentes distribuições, kernels e políticas; o caminho de sucesso foi validado em runner Ubuntu do GitHub Actions.
- PID namespace e ciclo de vida de init/reaper interno.
- Montagem de root filesystem e isolamento efetivo de filesystem.
- Seccomp.
- Redução de privilégios e política de capacidades.
- API IPC/HTTP para clientes.
- SQLite, pilha LIFO e persistência.
- Compartilhamento multi-IA e controle de permissões.
- Compilação e execução da suíte no ambiente local/alvo do usuário; a suíte já passou no CI Ubuntu.
- Teste positivo da integração em hierarquia cgroups v2 delegada.
- Verificação real de limites de memória/CPU e métricas.
- Testes reais de criação de namespaces com permissões controladas.

A suíte foi compilada e executada no CI Ubuntu com C11 estrito (`-Wall -Wextra -Wpedantic -Werror`). O teste de integração confirmou a criação e o mapeamento do user namespace nesse runner. Isso não substitui testes no ambiente local/alvo nem comprova isolamento de filesystem. Cada recurso só deve ser marcado como validado após implementação, testes apropriados e registro das evidências.

Consulte [a fundação arquitetural](docs/architecture/FOUNDATION.md), [o módulo Core](docs/modules/CORE.md), [o Process Manager](docs/modules/PROCESS_MANAGER.md), [Execution Control](docs/modules/EXECUTION_CONTROL.md), [Resource Manager](docs/modules/RESOURCE_MANAGER.md), [Namespace Manager](docs/modules/NAMESPACE_MANAGER.md), [User Namespace Manager](docs/modules/USER_NAMESPACE_MANAGER.md), [Filesystem Manager](docs/modules/FILESYSTEM_MANAGER.md) e [o roadmap](docs/roadmap/ROADMAP.md).

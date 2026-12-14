# Grifo Sandbox

**Estado:** Core, Process Manager e controles iniciais de execução implementados; Resource Manager inicial para cgroups v2 implementado; integração automática e isolamento de contêiner ainda não implementados.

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
│       └── resource.h
├── src/
│   ├── core/
│   │   └── runtime.c
│   └── runtime/
│       ├── process.c
│       └── resource.c
├── tests/
│   ├── test_core.c
│   ├── test_process.c
│   └── test_resource.c
├── build/                 # gerado localmente; ignorado pelo Git
└── docs/
    ├── architecture/
    ├── modules/
    │   ├── CORE.md
    │   ├── PROCESS_MANAGER.md
    │   ├── EXECUTION_CONTROL.md
    │   └── RESOURCE_MANAGER.md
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

O Core fornece o ciclo de vida básico do runtime. O Process Manager executa processos filhos de forma síncrona, captura stdout/stderr e aplica limites opcionais de tempo e saída. O Resource Manager administra grupos cgroups v2 em uma hierarquia previamente delegada.

## Estado e evidências

Implementado:
- API pública inicial do Core e ciclo de vida mínimo em C11.
- Process Manager com execução direta via `execvp`, captura separada de stdout/stderr e resultado de processo.
- Grupo de processos próprio por execução.
- Timeout opcional e encerramento do grupo ao expirar.
- Limite opcional de captura por fluxo, com descarte controlado do excedente.
- Resource Manager inicial para cgroups v2: criação de grupo, configuração de `memory.max` e `cpu.max`, associação manual de PID e leitura inicial de métricas.
- Testes automatizados escritos para Core, Process Manager e validação de argumentos do Resource Manager.

Ainda não implementado ou validado:
- Associação automática do processo ao cgroup antes de `exec`.
- Verificação de limites em ambiente cgroups v2 delegado.
- Isolamento de filesystem, namespaces e seccomp.
- Redução de privilégios e política de capacidades.
- API IPC/HTTP para clientes.
- SQLite, pilha LIFO e persistência.
- Compartilhamento multi-IA e controle de permissões.

A existência dos testes não significa que tenham sido compilados ou executados neste ambiente. Cada recurso só deve ser marcado como validado após compilação, execução dos testes e registro das evidências.

Consulte [a fundação arquitetural](docs/architecture/FOUNDATION.md), [o módulo Core](docs/modules/CORE.md), [o Process Manager](docs/modules/PROCESS_MANAGER.md), [Execution Control](docs/modules/EXECUTION_CONTROL.md), [Resource Manager](docs/modules/RESOURCE_MANAGER.md) e [o roadmap](docs/roadmap/ROADMAP.md).

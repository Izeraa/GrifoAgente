# Grifo Sandbox

**Estado:** Core e Process Manager iniciais implementados; isolamento de contêiner ainda não implementado.

O Grifo Sandbox é um projeto autocontido de execução isolada de ambientes e comandos para IAs e aplicações. Ele poderá ser utilizado pelo Grifo Agent, MuseCpp e projetos independentes.

## Independência

Esta pasta foi criada dentro do repositório Grifo Agent por conveniência inicial. Ela deverá permanecer autocontida para permitir sua futura extração para um repositório Git próprio.

Código, módulos, dependências, configurações, bancos de dados, testes e documentação específicos do Sandbox devem permanecer dentro de `GrifoSandbox/`. Não criar dependências obrigatórias em arquivos ou módulos externos ao diretório.

## Direção técnica

- Runtime principal em C11.
- Organização inspirada na separação de responsabilidades do Cargo, adaptada ao ecossistema C.
- API independente da linguagem usada pelo cliente.
- Integração planejada com recursos Linux, incluindo namespaces e cgroups.
- Filesystem temporário e ambientes persistentes durante a sessão.
- Execução planejada de comandos com captura de stdout, stderr e código de saída.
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
│       └── core.h
├── src/
│   └── core/
│       └── runtime.c
├── tests/
│   └── test_core.c
├── build/                 # gerado localmente; ignorado pelo Git
└── docs/
    ├── architecture/
    ├── modules/
    │   └── CORE.md
    ├── roadmap/
    └── ...
```

Os diretórios de módulos futuros serão criados quando houver implementação correspondente. Não manter diretórios vazios apenas para antecipar uma árvore extensa.

## Compilar e testar

Requer um compilador C compatível com C11 e Make:

```sh
make
make test
make clean
```

O Core fornece o ciclo de vida básico do runtime. O Process Manager executa processos filhos de forma síncrona e captura stdout, stderr e código de saída.

## Estado e evidências

Implementado nesta etapa:
- API pública inicial do Core.
- Implementação do ciclo de vida mínimo em C11.
- Testes unitários do contrato do Core.
- Makefile com alvos `all`, `test` e `clean`.

Ainda não implementado:
- Execução de processos e captura de saída.
- Namespaces, cgroups, seccomp e filesystem isolado.
- API IPC/HTTP para clientes.
- SQLite, pilha LIFO e persistência.
- Compartilhamento multi-IA e controle de permissões.

A existência dos testes não significa que tenham sido executados neste ambiente. Cada recurso só deve ser marcado como concluído após compilação, execução dos testes e registro das evidências.

Consulte [a fundação arquitetural](docs/architecture/FOUNDATION.md), [o módulo Core](docs/modules/CORE.md) e [o roadmap](docs/roadmap/ROADMAP.md).

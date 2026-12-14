# Grifo Sandbox

**Estado:** proposta e estrutura inicial; implementação ainda não iniciada.

O Grifo Sandbox é um projeto autocontido de execução isolada de ambientes e comandos para IAs e aplicações. Ele poderá ser utilizado pelo Grifo Agent, MuseCpp e projetos independentes.

## Independência

Esta pasta foi criada dentro do repositório Grifo Agent por conveniência inicial. Ela deverá permanecer autocontida para permitir sua futura extração para um repositório Git próprio.

Código, módulos, dependências, configurações, bancos SQLite, testes e documentação específicos do Sandbox devem permanecer dentro de `GrifoSandbox/`. Não criar dependências obrigatórias em arquivos ou módulos externos ao diretório.

## Direção técnica inicial

- Runtime preferencial em C.
- API independente da linguagem usada pelo cliente.
- Integração com recursos Linux, incluindo namespaces e cgroups.
- Filesystem temporário e ambientes persistentes durante a sessão.
- Execução de comandos com captura de stdout, stderr e código de saída.
- SQLite próprio para estado e pilha de execução LIFO.
- Compartilhamento controlado de um ambiente entre IAs do mesmo projeto.
- Segurança, limites de recursos e rastreabilidade desde o início.

Python poderá ser usado em ferramentas auxiliares quando trouxer vantagem, sem ser dependência obrigatória do runtime.

## Estrutura prevista

```text
GrifoSandbox/
├── src/
├── include/
├── database/
├── environments/
├── tests/
├── config/
├── scripts/
└── docs/
    ├── architecture/
    ├── api/
    ├── database/
    ├── security/
    └── roadmap/
```

A estrutura é uma direção inicial, não uma declaração de módulos implementados.

## Estado e evidências

Todos os recursos descritos são objetivos arquiteturais. Nenhum runtime, isolamento, API ou banco está implementado ou validado apenas por existir esta documentação.

Consulte [a fundação arquitetural](docs/architecture/FOUNDATION.md) e [o roadmap](docs/roadmap/ROADMAP.md).

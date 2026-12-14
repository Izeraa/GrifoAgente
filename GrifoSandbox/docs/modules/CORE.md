# Core — núcleo do Grifo Sandbox

**Estado:** implementação inicial em C11.

## Responsabilidade

O módulo Core fornece o ciclo de vida mínimo do runtime. Ele não executa processos, não cria contêineres e não aplica isolamento.

## API pública

A interface está em `include/grifo_sandbox/core.h`:

- `gs_runtime_init`: inicializa uma instância.
- `gs_runtime_shutdown`: encerra uma instância inicializada.
- `gs_runtime_get_state`: consulta o estado.
- `gs_status_string`: converte códigos de estado em descrições.
- `gs_version_string`: informa a versão da biblioteca.

## Estados

- `GS_RUNTIME_UNINITIALIZED`: estado inicial informado pelo cliente.
- `GS_RUNTIME_READY`: runtime inicializado.
- `GS_RUNTIME_STOPPED`: runtime encerrado.

Uma instância parada pode ser inicializada novamente. Inicializar uma instância já ativa ou encerrar uma instância que não esteja ativa retorna `GS_ERROR_INVALID_STATE`.

## Compilação e teste

Na pasta `GrifoSandbox/`:

```sh
make
make test
make clean
```

Os testes atuais verificam apenas o contrato do ciclo de vida. Eles não validam isolamento, execução de processos ou segurança de contêineres.

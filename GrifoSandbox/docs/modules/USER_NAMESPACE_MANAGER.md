# User Namespace Manager

**Estado:** implementação inicial Linux; criação de user namespace no filho e mapeamento de uma faixa UID/GID pelo pai integrados ao Process Manager.

## Responsabilidade

Criar uma identidade de usuário/grupo isolada para o processo do Sandbox e permitir que o pai configure os mapas antes de liberar a execução do comando.

O módulo não concede privilégios no hospedeiro, não altera a identidade do processo pai e não escolhe automaticamente quais IDs externos o cliente pode mapear.

## API

Header: `include/grifo_sandbox/user_namespace.h`

Implementação: `src/runtime/user_namespace.c`

- `gs_user_namespace_config_validate(config)`: valida os intervalos sem efeitos colaterais.
- `gs_user_namespace_enter()`: chama `unshare(CLONE_NEWUSER)` no processo filho.
- `gs_user_namespace_map_process(pid, config)`: configura `/proc/<pid>/setgroups`, `uid_map` e `gid_map`.
- `gs_user_namespace_status_string(status)`: descrição textual do resultado.

A configuração representa uma faixa contígua de UID e uma faixa contígua de GID:

- `uid_inside`, `uid_outside`, `uid_count`;
- `gid_inside`, `gid_outside`, `gid_count`.

A validação impede contagens zero e overflow de intervalos. A permissão para mapear IDs externos é validada pelo kernel durante a escrita em procfs.

## Handshake pai/filho

A API integrada é:

```c
gs_process_run_with_user_namespace(
    &spec, group, &namespaces, &user_namespace, &result);
```

Fluxo:

1. O filho é criado e permanece bloqueado se houver cgroup.
2. O pai associa o PID ao cgroup, se solicitado.
3. O filho chama `unshare(CLONE_NEWUSER)`.
4. O filho sinaliza ao pai que o namespace foi criado e aguarda.
5. O pai escreve `deny` em `/proc/<pid>/setgroups` quando disponível.
6. O pai grava `uid_map` e `gid_map`.
7. Só depois do sucesso o pai libera o filho.
8. O filho entra nos outros namespaces solicitados e chama `execvp`.

Se a criação ou qualquer escrita dos mapas falhar, o filho é encerrado e o comando do cliente não é executado. Um mapa escrito com sucesso não pode ser revertido; o processo e seu namespace são descartados em caso de falha posterior.

## Exemplo

Mapear o UID/GID efetivo do usuário hospedeiro para UID/GID 0 dentro do novo user namespace:

```c
#include <unistd.h>
#include "grifo_sandbox/user_namespace.h"

gs_user_namespace_config_t user_ns = {
    .uid_inside = 0,
    .uid_outside = (uint32_t)geteuid(),
    .uid_count = 1,
    .gid_inside = 0,
    .gid_outside = (uint32_t)getegid(),
    .gid_count = 1
};
```

O exemplo exige também incluir `<stdint.h>` para `uint32_t`.

## Limitações e segurança

- O kernel e a política local podem desabilitar user namespaces não privilegiados.
- O kernel valida os IDs externos e os intervalos solicitados.
- A implementação aceita uma faixa contígua por UID e GID.
- O fluxo não habilita grupos suplementares; `setgroups` é negado quando a interface procfs existe.
- Não há tentativa de obter root no host, modificar mapas do processo pai ou contornar políticas do sistema.
- O user namespace sozinho não fornece rootfs, seccomp, política de capabilities nem isolamento de kernel.
- A API atual não retorna erro detalhado do handshake; falhas de namespace/mapeamento aparecem como `GS_PROCESS_ERROR_SYSTEM`.

## Testes

`tests/test_user_namespace.c` valida configurações válidas, ponteiros nulos, contagens zero e overflow de intervalos.

`tests/test_user_namespace_integration.c` faz uma verificação prévia em processo filho. Se o kernel/política negar `CLONE_NEWUSER` com `EPERM` ou `EACCES`, o teste informa `SKIP`; se a criação for permitida, executa o fluxo completo do Process Manager, mapeia o UID/GID efetivo do host para ID 0 no namespace e confirma que `/usr/bin/id -u` retorna `0`. Falhas inesperadas no preflight ou no fluxo integrado falham o teste.

O alvo `make test` executa os dois testes. O CI compila com C11 estrito (`-Wall -Wextra -Wpedantic -Werror`) e executa a suíte em Ubuntu.

**Evidência de execução:** em 14/12/2026, o workflow `Grifo Sandbox CI` executou `make clean all` e `make test` com sucesso no commit `900e548084b32fab02817f0328965d1458c50eba`. O log confirmou `test_user_namespace_integration: namespace mapping and exec passed`, ou seja, nesse runner o preflight permitiu a criação do namespace, o mapeamento UID/GID e a execução do comando dentro dele.

Essa evidência cobre um ambiente Ubuntu do GitHub Actions, não uma matriz de distribuições, kernels e políticas. Um resultado `SKIP` em outro host comprova apenas que a restrição foi detectada; não comprova o caminho de sucesso do isolamento.

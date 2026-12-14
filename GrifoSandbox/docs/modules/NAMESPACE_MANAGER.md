# Namespace Manager

**Estado:** implementação inicial Linux; mount, network, IPC e UTS disponíveis. User Namespace Manager inicial implementado e integrado ao Process Manager; PID namespace ainda não implementado.

## Responsabilidade

Solicitar a entrada do processo filho em namespaces Linux selecionados, sem alterar os namespaces do processo hospedeiro que chamou a API.

## Namespaces disponíveis

| Flag Grifo | Namespace Linux | Observação |
|---|---|---|
| `GS_NAMESPACE_MOUNT` | `CLONE_NEWNS` | Após entrar, define propagação de mounts como private recursivamente. |
| `GS_NAMESPACE_NETWORK` | `CLONE_NEWNET` | Cria uma pilha de rede isolada, inicialmente sem configuração de interfaces. |
| `GS_NAMESPACE_IPC` | `CLONE_NEWIPC` | Isola objetos IPC System V e filas POSIX. |
| `GS_NAMESPACE_UTS` | `CLONE_NEWUTS` | Isola hostname e NIS domain. |

As flags são constantes próprias do Grifo e não devem ser confundidas com os valores `CLONE_*` do Linux.

## Integração com processos

Use `gs_process_run_with_namespaces(spec, group, config, result)`.

- O parâmetro `group` pode ser NULL.
- Quando há grupo, o processo é associado ao cgroup antes de ser liberado.
- O filho entra nos namespaces solicitados depois da liberação e antes de `execvp`.
- Falha ao entrar em qualquer namespace impede a execução do comando; o filho termina com código reservado 125.
- O chamador continua responsável pelo ciclo de vida do Resource Group.

Exemplo conceitual:

```c
gs_namespace_config_t ns = {
    .flags = GS_NAMESPACE_MOUNT | GS_NAMESPACE_NETWORK |
             GS_NAMESPACE_IPC | GS_NAMESPACE_UTS
};
gs_process_run_with_namespaces(&spec, &group, &ns, &result);
```

Verifique todos os retornos em código real. A entrada em namespaces pode falhar por falta de permissões, configuração do kernel ou restrições do ambiente.

## Permissões e limitações

A criação de mount, network, IPC e UTS namespaces pode exigir `CAP_SYS_ADMIN` no user namespace que governa o processo. O User Namespace Manager agora permite criar um user namespace no filho e configurar mapas UID/GID a partir do pai. Isso pode permitir que operações posteriores sejam autorizadas pelas capabilities dentro do novo user namespace, mas a disponibilidade de user namespaces não privilegiados depende do kernel e da política do sistema.

O mount namespace apenas separa a tabela de mounts e define propagação private. Ele **não** monta um root filesystem, não esconde automaticamente arquivos do hospedeiro e não configura `pivot_root` ou `chroot`.

O network namespace começa sem interfaces externas configuradas. Não há configuração de veth, loopback, firewall ou política de rede nesta versão.

Não implementados:
- PID namespace, que exige um processo filho adicional para executar dentro do novo namespace e uma estratégia de init/reaping.
- Cgroup namespace.
- Time namespace.
- Montagem e preparação de root filesystem.
- Seccomp e redução de capacidades.

Namespaces compartilham o kernel do hospedeiro. Esta implementação não deve ser tratada como isolamento suficiente para executar código hostil.

## Testes

Os testes unitários cobrem configuração vazia e rejeição de flags desconhecidas. Testes reais de criação de namespaces dependem de permissões e suporte do kernel e ainda precisam ser executados em ambiente controlado.

## User Namespace Manager

A criação e o mapeamento UID/GID são fornecidos por `user_namespace.h` e `user_namespace.c`.

- `gs_user_namespace_enter()` cria `CLONE_NEWUSER` no processo filho.
- `gs_user_namespace_map_process(pid, config)` é chamada pelo pai para escrever `uid_map` e `gid_map` em `/proc/<pid>/`.
- Antes de `gid_map`, o módulo tenta escrever `deny` em `setgroups`; ausência do arquivo em kernels antigos é aceita, outros erros interrompem a operação.
- O Process Manager mantém o filho bloqueado enquanto o pai configura os mapas. Só libera o filho após os dois mapas serem gravados com sucesso.
- Se a criação ou o mapeamento falhar, o comando não chega a `execvp`.

A configuração aceita uma faixa contígua por identidade. O kernel continua sendo a autoridade final: ele valida se o chamador tem permissão para mapear os IDs externos solicitados. A API não tenta obter privilégios nem ampliar os IDs autorizados.

Exemplo de mapeamento de uma identidade do host para UID/GID 0 dentro do user namespace:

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

Use a nova API integrada:

```c
gs_process_run_with_user_namespace(
    &spec, NULL, &other_namespaces, &user_ns, &result);
```

A API não configura grupos suplementares. Como o fluxo não privilegiado normalmente precisa negar `setgroups` antes de escrever `gid_map`, o processo não deve presumir que herdará os grupos suplementares do hospedeiro.

O mapeamento parcial não é tratado como sucesso. Se UID map for gravado mas GID map falhar, o processo filho é encerrado e o namespace descartado. Não há rollback de um mapa já gravado; o fail-closed é obtido descartando o processo/namespace.


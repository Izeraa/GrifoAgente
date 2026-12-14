# Namespace Manager

**Estado:** implementação inicial Linux; entrada em mount, network, IPC e UTS namespaces integrada ao Process Manager. User e PID namespaces ainda não implementados.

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

A criação desses namespaces normalmente exige `CAP_SYS_ADMIN` no user namespace que governa o processo, ou uma combinação apropriada de permissões e user namespace. Esta primeira versão não cria user namespace nem configura mapeamentos UID/GID; portanto, em ambientes comuns, pode exigir privilégios elevados.

O mount namespace apenas separa a tabela de mounts e define propagação private. Ele **não** monta um root filesystem, não esconde automaticamente arquivos do hospedeiro e não configura `pivot_root` ou `chroot`.

O network namespace começa sem interfaces externas configuradas. Não há configuração de veth, loopback, firewall ou política de rede nesta versão.

Não implementados:
- User namespace e escrita segura de `uid_map`/`gid_map`.
- PID namespace, que exige um processo filho adicional para executar dentro do novo namespace e uma estratégia de init/reaping.
- Cgroup namespace.
- Time namespace.
- Montagem e preparação de root filesystem.
- Seccomp e redução de capacidades.

Namespaces compartilham o kernel do hospedeiro. Esta implementação não deve ser tratada como isolamento suficiente para executar código hostil.

## Testes

Os testes unitários cobrem configuração vazia e rejeição de flags desconhecidas. Testes reais de criação de namespaces dependem de permissões e suporte do kernel e ainda precisam ser executados em ambiente controlado.

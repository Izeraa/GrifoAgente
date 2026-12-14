# Security Manager

**Estado:** implementação inicial opt-in: no_new_privs, remoção de capabilities, seccomp denylist e allowlist mínima experimental. O Profile Manager inicial resolve apenas o perfil MINIMAL e configurações CUSTOM.

## API
Header: `include/grifo_sandbox/security.h`.
- `gs_security_config_validate()`
- `gs_security_apply()`
- `gs_security_status_string()`
- `gs_security_profile_resolve()`
- `gs_security_profile_string()`

## Profile Manager

O Profile Manager oferece nomes estáveis para políticas de segurança sem alterar a estrutura legada `gs_security_config_t` nem ativar controles implicitamente.

| Perfil | Estado | Comportamento |
|---|---|---|
| `CUSTOM` | Implementado | Copia e valida a configuração fornecida pelo chamador. |
| `MINIMAL` | Experimental | Ativa `NO_NEW_PRIVS` e a allowlist seccomp mínima default-deny. |
| `SHELL` | Não implementado | Retorna `GS_SECURITY_ERROR_UNSUPPORTED_PROFILE`. |
| `DEVELOPMENT` | Não implementado | Retorna `GS_SECURITY_ERROR_UNSUPPORTED_PROFILE`. |
| `NETWORK` | Não implementado | Retorna `GS_SECURITY_ERROR_UNSUPPORTED_PROFILE`. |

Para CUSTOM, `custom_config` é obrigatório. Para os demais perfis, ele deve ser NULL. A função escreve em `resolved_config` somente após validar a solicitação; em caso de erro, a saída permanece inalterada. Perfis futuros só devem ser habilitados depois de uma allowlist revisada e testes representativos do workload.

## Integração

Depois de resolver um perfil, passe a configuração resultante para `gs_process_run_with_security()` ou `gs_process_run_with_filesystem_security()`. As APIs anteriores permanecem compatíveis e não ativam restrições implicitamente.

A política é aplicada no filho depois de namespaces/filesystem e antes da limpeza final de descritores e de `execvp`. Qualquer falha encerra o filho sem executar o comando solicitado.

## Capabilities

A implementação tenta remover todas as capabilities da bounding set, zera effective/permitted/inheritable via capset e limpa ambient. A bounding set é reduzida quando o processo possui CAP_SETPCAP; sem essa capability, a remoção da bounding set não é permitida pelo kernel, mas a configuração exige NO_NEW_PRIVS e zera os conjuntos de capabilities do processo antes do exec.

## Seccomp

O filtro denylist valida arquitetura (x86_64/aarch64) e retorna EPERM para syscalls sensíveis como mount, umount, pivot_root, ptrace, bpf, carregamento de módulos, reboot, swap, setns, unshare e keyctl. Também bloqueia interfaces modernas de montagem, perf_event_open, userfaultfd, io_uring, process_vm_readv/writev e pidfd_getfd. Demais syscalls são permitidas.

### Perfil allowlist mínimo

`GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL` instala um filtro separado com política padrão DENY (retorna EPERM) e permite apenas um conjunto pequeno de syscalls necessárias para inicialização de ELF dinâmico e operações básicas de leitura/escrita. O filtro valida a arquitetura e encerra o processo em caso de arquitetura incompatível ou ABI x32.

Este perfil é deliberadamente restritivo: não é um perfil para shell, compilador, rede ou aplicações gerais. Workloads que precisem de syscalls adicionais falharão e exigirão um perfil próprio, revisado e testado. Não amplie a lista automaticamente com base em tentativas do programa.

**Limitação crítica:** o perfil denylist continua com política padrão ALLOW; o allowlist mínimo é uma opção separada e experimental, não uma barreira completa contra código hostil. Ainda faltam perfis allowlist por workload, PID namespace, política de rede, testes privilegiados e revisão por arquitetura/kernel.

## Testes

Os testes verificam resolução de CUSTOM/MINIMAL, recusa explícita dos perfis ainda não implementados, configuração inválida, execução de `/bin/true` sob a allowlist mínima e, em `/proc/self/status`, NoNewPrivs=1, Seccomp=2, CapEff=0 e CapAmb=0 nos perfis correspondentes. A denylist é compilada apenas com syscalls disponíveis nos headers da plataforma. Depende do suporte do kernel e não substitui testes de exploração ou auditoria independente.

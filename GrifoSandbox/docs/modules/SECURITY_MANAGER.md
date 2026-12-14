# Security Manager

**Estado:** implementação inicial opt-in: no_new_privs, remoção de capabilities e filtro seccomp denylist.

## API
Header: `include/grifo_sandbox/security.h`.
- `gs_security_config_validate()`
- `gs_security_apply()`
- `gs_security_status_string()`

Flags: `GS_SECURITY_NO_NEW_PRIVS`, `GS_SECURITY_DROP_CAPABILITIES` e
`GS_SECURITY_RESTRICT_SYSCALLS`. Seccomp exige NO_NEW_PRIVS. Configuração
vazia é válida e não altera o processo.

## Integração
Use `gs_process_run_with_security()` ou
`gs_process_run_with_filesystem_security()`. As APIs anteriores permanecem
compatíveis e não ativam restrições implicitamente.

A política é aplicada no filho depois de namespaces/filesystem e antes da
limpeza final de descritores e de `execvp`. Qualquer falha encerra o filho sem
executar o comando solicitado.

## Capabilities
A implementação tenta remover todas as capabilities da bounding set, zera
effective/permitted/inheritable via capset e limpa ambient. A bounding set é
reduzida quando o processo possui CAP_SETPCAP; sem essa capability, a remoção
da bounding set não é permitida pelo kernel, mas a configuração exige
NO_NEW_PRIVS e zera os conjuntos de capabilities do processo antes do exec.

## Seccomp
O filtro valida arquitetura (x86_64/aarch64) e retorna EPERM para syscalls
sensíveis como mount, umount, pivot_root, ptrace, bpf, carregamento de módulos, reboot, swap, setns, unshare e keyctl.
Também bloqueia interfaces modernas de montagem (open_tree, move_mount, fsopen,
fsconfig, fsmount, fspick e mount_setattr), perf_event_open, userfaultfd,
io_uring, process_vm_readv/writev e pidfd_getfd. Demais syscalls são permitidas.

**Limitação crítica:** este é um perfil denylist com política padrão ALLOW, não
uma allowlist. Reduz superfície de ataque, mas não é uma barreira completa para
código hostil. Faltam perfis allowlist por workload, PID namespace, política de
rede, testes privilegiados e revisão por arquitetura/kernel.

## Testes
Os testes verificam em /proc/self/status NoNewPrivs=1, Seccomp=2, CapEff=0
e CapAmb=0 nos perfis correspondentes. A denylist é compilada apenas com
syscalls disponíveis nos headers da plataforma. Depende do suporte do kernel
e não substitui testes de exploração ou auditoria independente.

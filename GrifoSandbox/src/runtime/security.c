#define _GNU_SOURCE
#include "grifo_sandbox/security.h"
#include <errno.h>
#include <linux/audit.h>
#include <linux/capability.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>
#ifndef CAP_LAST_CAP
#define CAP_LAST_CAP 40
#endif
#define DENY_SYSCALL(nr) BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (nr), 0, 1), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (EPERM & SECCOMP_RET_DATA))
static int capability_last(void)
{
    FILE *stream = fopen("/proc/sys/kernel/cap_last_cap", "r");
    int value = CAP_LAST_CAP;
    if (stream != NULL) {
        if (fscanf(stream, "%d", &value) != 1 || value < 0 || value > 63)
            value = CAP_LAST_CAP;
        fclose(stream);
    }
    return value;
}

static int drop_capabilities(void)
{
    struct __user_cap_header_struct header;
    struct __user_cap_data_struct current[2] = {{0,0,0},{0,0,0}};
    struct __user_cap_data_struct empty[2] = {{0,0,0},{0,0,0}};
    int cap;
    int last_cap = capability_last();
    int has_setpcap;

    header.version = _LINUX_CAPABILITY_VERSION_3;
    header.pid = 0;
    if (syscall(SYS_capget, &header, current) != 0)
        return -1;

    has_setpcap = (current[CAP_SETPCAP / 32].effective &
                   (1u << (CAP_SETPCAP % 32))) != 0;
    if (has_setpcap) {
        for (cap = 0; cap <= last_cap; ++cap) {
            if (prctl(PR_CAPBSET_DROP, cap, 0, 0, 0) != 0)
                return -1;
        }
    }

    if (syscall(SYS_capset, &header, empty) != 0)
        return -1;

    /* Clearing permitted and inheritable sets also clears ambient capabilities. */
    return 0;
}
static int install_syscall_denylist(void)
{
#if defined(__x86_64__)
    const uint32_t audit_arch=AUDIT_ARCH_X86_64;
#elif defined(__aarch64__)
    const uint32_t audit_arch=AUDIT_ARCH_AARCH64;
#else
#error "Grifo Sandbox seccomp currently supports x86_64 and aarch64"
#endif
    struct sock_filter filter[] = {
        BPF_STMT(BPF_LD|BPF_W|BPF_ABS,(uint32_t)offsetof(struct seccomp_data,arch)),
        BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,audit_arch,1,0),
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_KILL_PROCESS),
        BPF_STMT(BPF_LD|BPF_W|BPF_ABS,(uint32_t)offsetof(struct seccomp_data,nr)),
#if defined(__x86_64__)
        BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, 0x40000000u, 0, 1),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS),
#endif
#ifdef __NR_mount
        DENY_SYSCALL(__NR_mount),
#endif
#ifdef __NR_umount2
        DENY_SYSCALL(__NR_umount2),
#endif
#ifdef __NR_pivot_root
        DENY_SYSCALL(__NR_pivot_root),
#endif
#ifdef __NR_ptrace
        DENY_SYSCALL(__NR_ptrace),
#endif
#ifdef __NR_bpf
        DENY_SYSCALL(__NR_bpf),
#endif
#ifdef __NR_kexec_load
        DENY_SYSCALL(__NR_kexec_load),
#endif
#ifdef __NR_init_module
        DENY_SYSCALL(__NR_init_module),
#endif
#ifdef __NR_finit_module
        DENY_SYSCALL(__NR_finit_module),
#endif
#ifdef __NR_delete_module
        DENY_SYSCALL(__NR_delete_module),
#endif
#ifdef __NR_open_by_handle_at
        DENY_SYSCALL(__NR_open_by_handle_at),
#endif
/* Modern interfaces that can expand kernel attack surface or bypass
 * older mount/syscall restrictions. Keep these conditional for older libc
 * and kernel header combinations. */
#ifdef __NR_open_tree
        DENY_SYSCALL(__NR_open_tree),
#endif
#ifdef __NR_move_mount
        DENY_SYSCALL(__NR_move_mount),
#endif
#ifdef __NR_fsopen
        DENY_SYSCALL(__NR_fsopen),
#endif
#ifdef __NR_fsconfig
        DENY_SYSCALL(__NR_fsconfig),
#endif
#ifdef __NR_fsmount
        DENY_SYSCALL(__NR_fsmount),
#endif
#ifdef __NR_fspick
        DENY_SYSCALL(__NR_fspick),
#endif
#ifdef __NR_mount_setattr
        DENY_SYSCALL(__NR_mount_setattr),
#endif
#ifdef __NR_perf_event_open
        DENY_SYSCALL(__NR_perf_event_open),
#endif
#ifdef __NR_userfaultfd
        DENY_SYSCALL(__NR_userfaultfd),
#endif
#ifdef __NR_io_uring_setup
        DENY_SYSCALL(__NR_io_uring_setup),
#endif
#ifdef __NR_io_uring_register
        DENY_SYSCALL(__NR_io_uring_register),
#endif
#ifdef __NR_io_uring_enter
        DENY_SYSCALL(__NR_io_uring_enter),
#endif
#ifdef __NR_process_vm_readv
        DENY_SYSCALL(__NR_process_vm_readv),
#endif
#ifdef __NR_process_vm_writev
        DENY_SYSCALL(__NR_process_vm_writev),
#endif
#ifdef __NR_pidfd_getfd
        DENY_SYSCALL(__NR_pidfd_getfd),
#endif
#ifdef __NR_reboot
        DENY_SYSCALL(__NR_reboot),
#endif
#ifdef __NR_swapon
        DENY_SYSCALL(__NR_swapon),
#endif
#ifdef __NR_swapoff
        DENY_SYSCALL(__NR_swapoff),
#endif
#ifdef __NR_setns
        DENY_SYSCALL(__NR_setns),
#endif
#ifdef __NR_unshare
        DENY_SYSCALL(__NR_unshare),
#endif
#ifdef __NR_keyctl
        DENY_SYSCALL(__NR_keyctl),
#endif
#ifdef __NR_add_key
        DENY_SYSCALL(__NR_add_key),
#endif
#ifdef __NR_request_key
        DENY_SYSCALL(__NR_request_key),
#endif
        BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_ALLOW)
    };
    struct sock_fprog program={(unsigned short)(sizeof(filter)/sizeof(filter[0])),filter};
    return prctl(PR_SET_SECCOMP,SECCOMP_MODE_FILTER,&program)==0 ? 0 : -1;
}
#define ALLOW_SYSCALL(nr) BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (nr), 0, 1), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW)

static int install_minimal_allowlist(void)
{
#if defined(__x86_64__)
    const uint32_t audit_arch = AUDIT_ARCH_X86_64;
#elif defined(__aarch64__)
    const uint32_t audit_arch = AUDIT_ARCH_AARCH64;
#else
#error "Grifo Sandbox seccomp currently supports x86_64 and aarch64"
#endif
    struct sock_filter filter[] = {
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS,
                 (uint32_t)offsetof(struct seccomp_data, arch)),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, audit_arch, 1, 0),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS),
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS,
                 (uint32_t)offsetof(struct seccomp_data, nr)),
#if defined(__x86_64__)
        BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, 0x40000000u, 0, 1),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS),
#endif
        /* Minimal dynamic ELF startup + ordinary read/write process work. */
#ifdef __NR_read
        ALLOW_SYSCALL(__NR_read),
#endif
#ifdef __NR_write
        ALLOW_SYSCALL(__NR_write),
#endif
#ifdef __NR_close
        ALLOW_SYSCALL(__NR_close),
#endif
#ifdef __NR_fstat
        ALLOW_SYSCALL(__NR_fstat),
#endif
#ifdef __NR_newfstatat
        ALLOW_SYSCALL(__NR_newfstatat),
#endif
#ifdef __NR_lseek
        ALLOW_SYSCALL(__NR_lseek),
#endif
#ifdef __NR_mmap
        ALLOW_SYSCALL(__NR_mmap),
#endif
#ifdef __NR_mprotect
        ALLOW_SYSCALL(__NR_mprotect),
#endif
#ifdef __NR_munmap
        ALLOW_SYSCALL(__NR_munmap),
#endif
#ifdef __NR_madvise
        ALLOW_SYSCALL(__NR_madvise),
#endif
#ifdef __NR_mremap
        ALLOW_SYSCALL(__NR_mremap),
#endif
#ifdef __NR_brk
        ALLOW_SYSCALL(__NR_brk),
#endif
#ifdef __NR_rt_sigaction
        ALLOW_SYSCALL(__NR_rt_sigaction),
#endif
#ifdef __NR_rt_sigprocmask
        ALLOW_SYSCALL(__NR_rt_sigprocmask),
#endif
#ifdef __NR_rt_sigreturn
        ALLOW_SYSCALL(__NR_rt_sigreturn),
#endif
#ifdef __NR_pread64
        ALLOW_SYSCALL(__NR_pread64),
#endif
#ifdef __NR_access
        ALLOW_SYSCALL(__NR_access),
#endif
#ifdef __NR_openat
        ALLOW_SYSCALL(__NR_openat),
#endif
#ifdef __NR_arch_prctl
        ALLOW_SYSCALL(__NR_arch_prctl),
#endif
#ifdef __NR_set_tid_address
        ALLOW_SYSCALL(__NR_set_tid_address),
#endif
#ifdef __NR_set_robust_list
        ALLOW_SYSCALL(__NR_set_robust_list),
#endif
#ifdef __NR_rseq
        ALLOW_SYSCALL(__NR_rseq),
#endif
#ifdef __NR_prlimit64
        ALLOW_SYSCALL(__NR_prlimit64),
#endif
#ifdef __NR_getrandom
        ALLOW_SYSCALL(__NR_getrandom),
#endif
#ifdef __NR_execve
        ALLOW_SYSCALL(__NR_execve),
#endif
#ifdef __NR_exit
        ALLOW_SYSCALL(__NR_exit),
#endif
#ifdef __NR_exit_group
        ALLOW_SYSCALL(__NR_exit_group),
#endif
#ifdef __NR_futex
        ALLOW_SYSCALL(__NR_futex),
#endif
#ifdef __NR_clock_gettime
        ALLOW_SYSCALL(__NR_clock_gettime),
#endif
#ifdef __NR_getpid
        ALLOW_SYSCALL(__NR_getpid),
#endif
#ifdef __NR_getuid
        ALLOW_SYSCALL(__NR_getuid),
#endif
#ifdef __NR_geteuid
        ALLOW_SYSCALL(__NR_geteuid),
#endif
#ifdef __NR_getgid
        ALLOW_SYSCALL(__NR_getgid),
#endif
#ifdef __NR_getegid
        ALLOW_SYSCALL(__NR_getegid),
#endif
#ifdef __NR_uname
        ALLOW_SYSCALL(__NR_uname),
#endif
#ifdef __NR_ioctl
        ALLOW_SYSCALL(__NR_ioctl),
#endif
#ifdef __NR_fcntl
        ALLOW_SYSCALL(__NR_fcntl),
#endif
#ifdef __NR_getcwd
        ALLOW_SYSCALL(__NR_getcwd),
#endif
#ifdef __NR_readlink
        ALLOW_SYSCALL(__NR_readlink),
#endif
#ifdef __NR_readlinkat
        ALLOW_SYSCALL(__NR_readlinkat),
#endif
#ifdef __NR_statx
        ALLOW_SYSCALL(__NR_statx),
#endif
#ifdef __NR_getdents64
        ALLOW_SYSCALL(__NR_getdents64),
#endif
#ifdef __NR_dup
        ALLOW_SYSCALL(__NR_dup),
#endif
#ifdef __NR_dup2
        ALLOW_SYSCALL(__NR_dup2),
#endif
#ifdef __NR_dup3
        ALLOW_SYSCALL(__NR_dup3),
#endif
#ifdef __NR_writev
        ALLOW_SYSCALL(__NR_writev),
#endif
#ifdef __NR_readv
        ALLOW_SYSCALL(__NR_readv),
#endif
#ifdef __NR_restart_syscall
        ALLOW_SYSCALL(__NR_restart_syscall),
#endif
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | (EPERM & SECCOMP_RET_DATA))
    };
    struct sock_fprog program = {
        (unsigned short)(sizeof(filter) / sizeof(filter[0])), filter
    };
    return prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &program) == 0 ? 0 : -1;
}

gs_security_status_t gs_security_profile_resolve(
    gs_security_profile_t profile,
    const gs_security_config_t *custom_config,
    gs_security_config_t *resolved_config)
{
    gs_security_config_t candidate;

    if (resolved_config == NULL)
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;

    switch (profile) {
    case GS_SECURITY_PROFILE_CUSTOM:
        if (custom_config == NULL)
            return GS_SECURITY_ERROR_INVALID_ARGUMENT;
        candidate = *custom_config;
        break;
    case GS_SECURITY_PROFILE_MINIMAL:
        if (custom_config != NULL)
            return GS_SECURITY_ERROR_INVALID_ARGUMENT;
        candidate.flags = GS_SECURITY_NO_NEW_PRIVS |
                          GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL;
        break;
    case GS_SECURITY_PROFILE_SHELL:
    case GS_SECURITY_PROFILE_DEVELOPMENT:
    case GS_SECURITY_PROFILE_NETWORK:
        return GS_SECURITY_ERROR_UNSUPPORTED_PROFILE;
    default:
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;
    }

    if (gs_security_config_validate(&candidate) != GS_SECURITY_OK)
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;

    *resolved_config = candidate;
    return GS_SECURITY_OK;
}

const char *gs_security_profile_string(gs_security_profile_t profile)
{
    switch (profile) {
    case GS_SECURITY_PROFILE_CUSTOM: return "custom";
    case GS_SECURITY_PROFILE_MINIMAL: return "minimal";
    case GS_SECURITY_PROFILE_SHELL: return "shell";
    case GS_SECURITY_PROFILE_DEVELOPMENT: return "development";
    case GS_SECURITY_PROFILE_NETWORK: return "network";
    default: return "unknown";
    }
}

gs_security_status_t gs_security_config_validate(const gs_security_config_t *config)
{
    if (config==NULL || (config->flags & ~GS_SECURITY_SUPPORTED_MASK)!=0)
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;
    if ((config->flags & (GS_SECURITY_RESTRICT_SYSCALLS |
                          GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL |
                          GS_SECURITY_DROP_CAPABILITIES)) != 0 &&
        (config->flags & GS_SECURITY_NO_NEW_PRIVS) == 0)
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;
    if ((config->flags & (GS_SECURITY_RESTRICT_SYSCALLS |
                          GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL)) ==
        (GS_SECURITY_RESTRICT_SYSCALLS |
         GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL))
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;
    return GS_SECURITY_OK;
}
gs_security_status_t gs_security_apply(const gs_security_config_t *config)
{
    if (gs_security_config_validate(config)!=GS_SECURITY_OK)
        return GS_SECURITY_ERROR_INVALID_ARGUMENT;
    if ((config->flags & GS_SECURITY_DROP_CAPABILITIES)!=0 && drop_capabilities()!=0)
        return GS_SECURITY_ERROR_SYSTEM;
    if ((config->flags & GS_SECURITY_NO_NEW_PRIVS)!=0 &&
        prctl(PR_SET_NO_NEW_PRIVS,1,0,0,0)!=0)
        return GS_SECURITY_ERROR_SYSTEM;
    if ((config->flags & GS_SECURITY_RESTRICT_SYSCALLS) != 0 &&
        install_syscall_denylist() != 0)
        return GS_SECURITY_ERROR_SYSTEM;
    if ((config->flags & GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL) != 0 &&
        install_minimal_allowlist() != 0)
        return GS_SECURITY_ERROR_SYSTEM;
    return GS_SECURITY_OK;
}
const char *gs_security_status_string(gs_security_status_t status)
{
    switch(status) {
    case GS_SECURITY_OK: return "success";
    case GS_SECURITY_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_SECURITY_ERROR_SYSTEM: return "system call failed";
    case GS_SECURITY_ERROR_UNSUPPORTED_PROFILE: return "unsupported security profile";
    default: return "unknown security status";
    }
}

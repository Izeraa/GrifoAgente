#ifndef GRIFO_SANDBOX_SECURITY_H
#define GRIFO_SANDBOX_SECURITY_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef enum gs_security_status {
    GS_SECURITY_OK = 0,
    GS_SECURITY_ERROR_INVALID_ARGUMENT,
    GS_SECURITY_ERROR_SYSTEM
} gs_security_status_t;
#define GS_SECURITY_NO_NEW_PRIVS      (1u << 0)
#define GS_SECURITY_DROP_CAPABILITIES (1u << 1)
#define GS_SECURITY_RESTRICT_SYSCALLS (1u << 2) /* denylist, default ALLOW */
#define GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL (1u << 3) /* default DENY */
#define GS_SECURITY_SUPPORTED_MASK (GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_DROP_CAPABILITIES | GS_SECURITY_RESTRICT_SYSCALLS | GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL)
typedef struct gs_security_config { uint32_t flags; } gs_security_config_t;
#define GS_SECURITY_CONFIG_INIT { 0 }
/* Allowlist is intentionally conservative; workload compatibility must be tested. */
gs_security_status_t gs_security_config_validate(const gs_security_config_t *config);
gs_security_status_t gs_security_apply(const gs_security_config_t *config);
const char *gs_security_status_string(gs_security_status_t status);
#ifdef __cplusplus
}
#endif
#endif

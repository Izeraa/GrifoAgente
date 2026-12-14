#ifndef GRIFO_SANDBOX_SECURITY_H
#define GRIFO_SANDBOX_SECURITY_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef enum gs_security_status {
    GS_SECURITY_OK = 0,
    GS_SECURITY_ERROR_INVALID_ARGUMENT,
    GS_SECURITY_ERROR_SYSTEM,
    GS_SECURITY_ERROR_UNSUPPORTED_PROFILE
} gs_security_status_t;
typedef enum gs_security_profile {
    GS_SECURITY_PROFILE_CUSTOM = 0,
    GS_SECURITY_PROFILE_MINIMAL,
    GS_SECURITY_PROFILE_SHELL,
    GS_SECURITY_PROFILE_DEVELOPMENT,
    GS_SECURITY_PROFILE_NETWORK
} gs_security_profile_t;
#define GS_SECURITY_NO_NEW_PRIVS      (1u << 0)
#define GS_SECURITY_DROP_CAPABILITIES (1u << 1)
#define GS_SECURITY_RESTRICT_SYSCALLS (1u << 2) /* denylist, default ALLOW */
#define GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL (1u << 3) /* default DENY */
#define GS_SECURITY_SUPPORTED_MASK (GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_DROP_CAPABILITIES | GS_SECURITY_RESTRICT_SYSCALLS | GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL)
typedef struct gs_security_config { uint32_t flags; } gs_security_config_t;
#define GS_SECURITY_CONFIG_INIT { 0 }
/* Resolve a named profile. CUSTOM copies custom_config; other profiles reject it. */
gs_security_status_t gs_security_profile_resolve(
    gs_security_profile_t profile,
    const gs_security_config_t *custom_config,
    gs_security_config_t *resolved_config);
/* Allowlist is intentionally conservative; workload compatibility must be tested. */
gs_security_status_t gs_security_config_validate(const gs_security_config_t *config);
gs_security_status_t gs_security_apply(const gs_security_config_t *config);
const char *gs_security_status_string(gs_security_status_t status);
const char *gs_security_profile_string(gs_security_profile_t profile);
#ifdef __cplusplus
}
#endif
#endif

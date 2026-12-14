#ifndef GRIFO_SANDBOX_NAMESPACE_H
#define GRIFO_SANDBOX_NAMESPACE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_namespace_status {
    GS_NAMESPACE_OK = 0,
    GS_NAMESPACE_ERROR_INVALID_ARGUMENT,
    GS_NAMESPACE_ERROR_SYSTEM
} gs_namespace_status_t;

/* Grifo-owned flags; these are not Linux CLONE_* values. */
#define GS_NAMESPACE_MOUNT   (1u << 0)
#define GS_NAMESPACE_NETWORK (1u << 1)
#define GS_NAMESPACE_IPC     (1u << 2)
#define GS_NAMESPACE_UTS     (1u << 3)
#define GS_NAMESPACE_PID     (1u << 4)
#define GS_NAMESPACE_SUPPORTED_MASK \
    (GS_NAMESPACE_MOUNT | GS_NAMESPACE_NETWORK | GS_NAMESPACE_IPC | \
     GS_NAMESPACE_UTS | GS_NAMESPACE_PID)

typedef struct gs_namespace_config {
    uint32_t flags;
} gs_namespace_config_t;

#define GS_NAMESPACE_CONFIG_INIT { 0 }

/* Validate the requested namespace set without changing the calling process. */
gs_namespace_status_t gs_namespace_config_validate(
    const gs_namespace_config_t *config);

/*
 * Enter the requested namespaces in the calling process.
 * Intended for the Sandbox launcher child, never the host process. When PID
 * is requested, this call only prepares a PID namespace; the caller MUST fork
 * afterward so the new child becomes PID 1. Mount propagation is made private.
 */
gs_namespace_status_t gs_namespace_enter(
    const gs_namespace_config_t *config);

const char *gs_namespace_status_string(gs_namespace_status_t status);

#ifdef __cplusplus
}
#endif
#endif

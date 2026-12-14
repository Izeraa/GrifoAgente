#ifndef GRIFO_SANDBOX_CORE_H
#define GRIFO_SANDBOX_CORE_H

#ifdef __cplusplus
extern "C" {
#endif

#define GRIFO_SANDBOX_VERSION_MAJOR 0
#define GRIFO_SANDBOX_VERSION_MINOR 1
#define GRIFO_SANDBOX_VERSION_PATCH 0

typedef enum gs_status {
    GS_OK = 0,
    GS_ERROR_INVALID_ARGUMENT,
    GS_ERROR_INVALID_STATE
} gs_status_t;

typedef enum gs_runtime_state {
    GS_RUNTIME_UNINITIALIZED = 0,
    GS_RUNTIME_READY,
    GS_RUNTIME_STOPPED
} gs_runtime_state_t;

/*
 * Initial runtime state container.
 * Future modules may extend the internal runtime without exposing
 * platform-specific implementation details to API clients.
 */
typedef struct gs_runtime {
    gs_runtime_state_t state;
} gs_runtime_t;

/* Initialize a runtime instance. A stopped instance may be initialized again. */
gs_status_t gs_runtime_init(gs_runtime_t *runtime);

/* Stop an initialized runtime instance. */
gs_status_t gs_runtime_shutdown(gs_runtime_t *runtime);

/* Read the current state. A null pointer is treated as uninitialized. */
gs_runtime_state_t gs_runtime_get_state(const gs_runtime_t *runtime);

/* Return a static, human-readable description of a status code. */
const char *gs_status_string(gs_status_t status);

/* Return the library version string. */
const char *gs_version_string(void);

#ifdef __cplusplus
}
#endif

#endif

#ifndef GRIFO_SANDBOX_PROCESS_H
#define GRIFO_SANDBOX_PROCESS_H

#include <stddef.h>
#include "grifo_sandbox/resource.h"
#include "grifo_sandbox/namespace.h"
#include "grifo_sandbox/user_namespace.h"
#include "grifo_sandbox/filesystem.h"
#include "grifo_sandbox/security.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_process_status {
    GS_PROCESS_OK = 0,
    GS_PROCESS_ERROR_INVALID_ARGUMENT,
    GS_PROCESS_ERROR_SYSTEM,
    GS_PROCESS_ERROR_NO_MEMORY
} gs_process_status_t;

typedef struct gs_process_spec {
    const char *const *argv;
    const char *working_directory;
    /* Zero means unlimited. Timeout covers the child and pipes held by descendants. */
    unsigned int timeout_ms;
    /* Maximum captured bytes for each stream. Zero means unlimited. */
    size_t max_output_bytes;
} gs_process_spec_t;

typedef struct gs_process_result {
    char *stdout_data;
    size_t stdout_size;
    char *stderr_data;
    size_t stderr_size;
    int exit_code;
    int term_signal;
    int timed_out;
    int output_truncated;
} gs_process_result_t;

/* argv is NULL-terminated; execution is direct (no implicit shell).
 * Each invocation runs in its own process group.
 */
gs_process_status_t gs_process_run(const gs_process_spec_t *spec,
                                   gs_process_result_t *result);

/* Child is attached to the cgroup before it is released to exec. */
gs_process_status_t gs_process_run_in_group(const gs_process_spec_t *spec,
                                            gs_resource_group_t *group,
                                            gs_process_result_t *result);

/*
 * Enter requested namespaces in the launcher child. group may be NULL; when
 * non-NULL, cgroup attachment happens before namespace entry. If
 * GS_NAMESPACE_PID is requested, the launcher prepares CLONE_NEWPID and forks
 * the Grifo init as PID 1; the init supervises the workload as its child.
 * The caller owns the namespace config and resource group.
 */
gs_process_status_t gs_process_run_with_namespaces(
    const gs_process_spec_t *spec,
    gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    gs_process_result_t *result);

/*
 * Create a user namespace in the child, let the parent write UID/GID maps,
 * then enter the requested additional namespaces before exec. group may be
 * NULL. The caller supplies host IDs that the kernel permits it to map.
 */
gs_process_status_t gs_process_run_with_user_namespace(
    const gs_process_spec_t *spec,
    gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    gs_process_result_t *result);

/*
 * Prepare a child with a private mount namespace and filesystem plan before
 * exec. A mount namespace is mandatory. user_namespace and group are optional.
 * spec->working_directory must be NULL; filesystem->working_directory is
 * interpreted relative to rootfs. The child pivots into rootfs and detaches
 * the old root before exec; the rootfs must contain the requested executable
 * and its runtime dependencies.
 */
gs_process_status_t gs_process_run_with_filesystem(
    const gs_process_spec_t *spec,
    gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_filesystem_config_t *filesystem,
    gs_process_result_t *result);

gs_process_status_t gs_process_run_with_security(
    const gs_process_spec_t *spec,
    gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_security_config_t *security,
    gs_process_result_t *result);

gs_process_status_t gs_process_run_with_filesystem_security(
    const gs_process_spec_t *spec,
    gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_filesystem_config_t *filesystem,
    const gs_security_config_t *security,
    gs_process_result_t *result);

void gs_process_result_free(gs_process_result_t *result);
const char *gs_process_status_string(gs_process_status_t status);

#ifdef __cplusplus
}
#endif
#endif

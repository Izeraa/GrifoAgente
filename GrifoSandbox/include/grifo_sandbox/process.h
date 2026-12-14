#ifndef GRIFO_SANDBOX_PROCESS_H
#define GRIFO_SANDBOX_PROCESS_H

#include <stddef.h>
#include "grifo_sandbox/resource.h"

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

/* Like gs_process_run, but the child is held before exec until its PID has
 * been attached to the supplied cgroups-v2 resource group. The caller owns
 * the group and remains responsible for destroying it after the run.
 */
gs_process_status_t gs_process_run_in_group(const gs_process_spec_t *spec,
                                            gs_resource_group_t *group,
                                            gs_process_result_t *result);

void gs_process_result_free(gs_process_result_t *result);
const char *gs_process_status_string(gs_process_status_t status);

#ifdef __cplusplus
}
#endif
#endif

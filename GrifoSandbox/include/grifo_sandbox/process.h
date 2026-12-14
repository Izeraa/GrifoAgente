#ifndef GRIFO_SANDBOX_PROCESS_H
#define GRIFO_SANDBOX_PROCESS_H
#include <stddef.h>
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
} gs_process_spec_t;
typedef struct gs_process_result {
    char *stdout_data;
    size_t stdout_size;
    char *stderr_data;
    size_t stderr_size;
    int exit_code;
    int term_signal;
} gs_process_result_t;
/* argv is NULL-terminated; execution is direct (no implicit shell). */
gs_process_status_t gs_process_run(const gs_process_spec_t *spec, gs_process_result_t *result);
void gs_process_result_free(gs_process_result_t *result);
const char *gs_process_status_string(gs_process_status_t status);
#ifdef __cplusplus
}
#endif
#endif

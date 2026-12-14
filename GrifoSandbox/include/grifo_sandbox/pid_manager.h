#ifndef GRIFO_SANDBOX_PID_MANAGER_H
#define GRIFO_SANDBOX_PID_MANAGER_H

#include <stddef.h>
#include <sys/types.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_pid_status {
    GS_PID_OK = 0,
    GS_PID_ERROR_INVALID_ARGUMENT,
    GS_PID_ERROR_SYSTEM
} gs_pid_status_t;

typedef struct gs_pid_config {
    unsigned int shutdown_grace_ms;
} gs_pid_config_t;

typedef struct gs_pid_result {
    pid_t workload_pid;
    int exit_code;
    int term_signal;
    int interrupted;
    int descendants_reaped;
} gs_pid_result_t;

#define GS_PID_CONFIG_INIT { 1000 }

/*
 * Run as the supervisor process (PID 1 inside a PID namespace).
 * Starts argv as a child, forwards termination signals, reaps adopted
 * descendants, and terminates remaining members of the workload process
 * group after the main command exits. This function does not create a
 * PID namespace; the launcher must arrange that before calling it.
 *
 * argv is NULL-terminated and is executed directly, without a shell.
 * A zero grace period selects the default of 1000 ms.
 */
gs_pid_status_t gs_pid_manager_supervise(
    const char *const argv[],
    const gs_pid_config_t *config,
    gs_pid_result_t *result);

const char *gs_pid_status_string(gs_pid_status_t status);

#ifdef __cplusplus
}
#endif
#endif

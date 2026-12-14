#ifndef GRIFO_SANDBOX_FD_MANAGER_H
#define GRIFO_SANDBOX_FD_MANAGER_H

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_fd_status {
    GS_FD_OK = 0,
    GS_FD_ERROR_INVALID_ARGUMENT,
    GS_FD_ERROR_SYSTEM
} gs_fd_status_t;

/*
 * Close every open file descriptor >= first_fd in the calling process.
 * Uses close_range() when available and a bounded RLIMIT_NOFILE fallback.
 * This operation is process-wide and should be called only in a child process
 * at a point where no internal control descriptor is still required.
 */
gs_fd_status_t gs_fd_close_from(int first_fd);

const char *gs_fd_status_string(gs_fd_status_t status);

#ifdef __cplusplus
}
#endif
#endif

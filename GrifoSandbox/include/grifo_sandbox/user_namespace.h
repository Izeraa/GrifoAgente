#ifndef GRIFO_SANDBOX_USER_NAMESPACE_H
#define GRIFO_SANDBOX_USER_NAMESPACE_H

#include <stdint.h>
#include <sys/types.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_user_namespace_status {
    GS_USER_NAMESPACE_OK = 0,
    GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT,
    GS_USER_NAMESPACE_ERROR_SYSTEM
} gs_user_namespace_status_t;

/*
 * One contiguous UID range and one contiguous GID range.
 * The kernel validates whether the caller may map the requested host IDs.
 */
typedef struct gs_user_namespace_config {
    uint32_t uid_inside;
    uint32_t uid_outside;
    uint32_t uid_count;
    uint32_t gid_inside;
    uint32_t gid_outside;
    uint32_t gid_count;
} gs_user_namespace_config_t;

#define GS_USER_NAMESPACE_CONFIG_INIT { 0, 0, 1, 0, 0, 1 }

/* Validate map ranges without changing process state. */
gs_user_namespace_status_t gs_user_namespace_config_validate(
    const gs_user_namespace_config_t *config);

/* Create a new user namespace in the calling child process. */
gs_user_namespace_status_t gs_user_namespace_enter(void);

/* Configure /proc/<pid>/{uid_map,gid_map} from the parent process. */
gs_user_namespace_status_t gs_user_namespace_map_process(
    pid_t process_id, const gs_user_namespace_config_t *config);

const char *gs_user_namespace_status_string(
    gs_user_namespace_status_t status);

#ifdef __cplusplus
}
#endif
#endif

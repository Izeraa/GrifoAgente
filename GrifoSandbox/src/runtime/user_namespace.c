#define _GNU_SOURCE
#include "grifo_sandbox/user_namespace.h"

#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

gs_user_namespace_status_t gs_user_namespace_config_validate(
    const gs_user_namespace_config_t *config)
{
    if (config == NULL || config->uid_count == 0 || config->gid_count == 0)
        return GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT;
    if (config->uid_inside > UINT32_MAX - (config->uid_count - 1) ||
        config->uid_outside > UINT32_MAX - (config->uid_count - 1) ||
        config->gid_inside > UINT32_MAX - (config->gid_count - 1) ||
        config->gid_outside > UINT32_MAX - (config->gid_count - 1))
        return GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT;
    return GS_USER_NAMESPACE_OK;
}

gs_user_namespace_status_t gs_user_namespace_enter(void)
{
#ifdef __linux__
    return unshare(CLONE_NEWUSER) == 0
               ? GS_USER_NAMESPACE_OK : GS_USER_NAMESPACE_ERROR_SYSTEM;
#else
    return GS_USER_NAMESPACE_ERROR_SYSTEM;
#endif
}

static int write_proc_file(pid_t process_id, const char *name,
                           const char *value, int optional)
{
    char path[96];
    int fd, saved_errno;
    size_t length = strlen(value), offset = 0;
    int written = snprintf(path, sizeof(path), "/proc/%ld/%s",
                           (long)process_id, name);
    if (written < 0 || (size_t)written >= sizeof(path)) return 0;
    fd = open(path, O_WRONLY | O_CLOEXEC);
    if (fd < 0) return optional && errno == ENOENT;
    while (offset < length) {
        ssize_t amount = write(fd, value + offset, length - offset);
        if (amount < 0 && errno == EINTR) continue;
        if (amount <= 0) {
            saved_errno = errno;
            (void)close(fd);
            errno = saved_errno;
            return 0;
        }
        offset += (size_t)amount;
    }
    return close(fd) == 0;
}

gs_user_namespace_status_t gs_user_namespace_map_process(
    pid_t process_id, const gs_user_namespace_config_t *config)
{
    char uid_map[96], gid_map[96];
    if (process_id <= 0 ||
        gs_user_namespace_config_validate(config) != GS_USER_NAMESPACE_OK)
        return GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT;

    /*
     * Denying setgroups is required before writing gid_map for an
     * unprivileged user namespace. Kernels without this proc entry are
     * accepted; all other errors fail closed.
     */
    if (!write_proc_file(process_id, "setgroups", "deny\n", 1))
        return GS_USER_NAMESPACE_ERROR_SYSTEM;

    if (snprintf(uid_map, sizeof(uid_map), "%u %u %u\n",
                 config->uid_inside, config->uid_outside,
                 config->uid_count) >= (int)sizeof(uid_map) ||
        snprintf(gid_map, sizeof(gid_map), "%u %u %u\n",
                 config->gid_inside, config->gid_outside,
                 config->gid_count) >= (int)sizeof(gid_map))
        return GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT;

    if (!write_proc_file(process_id, "uid_map", uid_map, 0) ||
        !write_proc_file(process_id, "gid_map", gid_map, 0))
        return GS_USER_NAMESPACE_ERROR_SYSTEM;
    return GS_USER_NAMESPACE_OK;
}

const char *gs_user_namespace_status_string(
    gs_user_namespace_status_t status)
{
    switch (status) {
    case GS_USER_NAMESPACE_OK: return "success";
    case GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_USER_NAMESPACE_ERROR_SYSTEM:
        return "user namespace operation failed or permission denied";
    default: return "unknown user namespace status";
    }
}

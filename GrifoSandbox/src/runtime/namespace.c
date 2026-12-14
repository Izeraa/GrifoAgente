#define _GNU_SOURCE
#include "grifo_sandbox/namespace.h"

#include <errno.h>
#include <sched.h>
#include <sys/mount.h>

gs_namespace_status_t gs_namespace_config_validate(
    const gs_namespace_config_t *config)
{
    if (config == NULL ||
        (config->flags & ~GS_NAMESPACE_SUPPORTED_MASK) != 0)
        return GS_NAMESPACE_ERROR_INVALID_ARGUMENT;
    return GS_NAMESPACE_OK;
}

gs_namespace_status_t gs_namespace_enter(
    const gs_namespace_config_t *config)
{
#ifdef __linux__
    int linux_flags = 0;
    if (gs_namespace_config_validate(config) != GS_NAMESPACE_OK)
        return GS_NAMESPACE_ERROR_INVALID_ARGUMENT;

    if (config->flags & GS_NAMESPACE_MOUNT) linux_flags |= CLONE_NEWNS;
    if (config->flags & GS_NAMESPACE_NETWORK) linux_flags |= CLONE_NEWNET;
    if (config->flags & GS_NAMESPACE_IPC) linux_flags |= CLONE_NEWIPC;
    if (config->flags & GS_NAMESPACE_UTS) linux_flags |= CLONE_NEWUTS;
    if (config->flags & GS_NAMESPACE_PID) linux_flags |= CLONE_NEWPID;

    if (linux_flags == 0) return GS_NAMESPACE_OK;
    if (unshare(linux_flags) != 0) return GS_NAMESPACE_ERROR_SYSTEM;

    /* Prevent mount events in this namespace from propagating to the host. */
    if ((config->flags & GS_NAMESPACE_MOUNT) != 0 &&
        mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL) != 0)
        return GS_NAMESPACE_ERROR_SYSTEM;

    return GS_NAMESPACE_OK;
#else
    (void)config;
    return GS_NAMESPACE_ERROR_SYSTEM;
#endif
}

const char *gs_namespace_status_string(gs_namespace_status_t status)
{
    switch (status) {
    case GS_NAMESPACE_OK: return "success";
    case GS_NAMESPACE_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_NAMESPACE_ERROR_SYSTEM: return "namespace operation failed or permission denied";
    default: return "unknown namespace status";
    }
}

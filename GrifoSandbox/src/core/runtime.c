#include "grifo_sandbox/core.h"

gs_status_t gs_runtime_init(gs_runtime_t *runtime)
{
    if (runtime == 0) {
        return GS_ERROR_INVALID_ARGUMENT;
    }

    if (runtime->state == GS_RUNTIME_READY) {
        return GS_ERROR_INVALID_STATE;
    }

    runtime->state = GS_RUNTIME_READY;
    return GS_OK;
}

gs_status_t gs_runtime_shutdown(gs_runtime_t *runtime)
{
    if (runtime == 0) {
        return GS_ERROR_INVALID_ARGUMENT;
    }

    if (runtime->state != GS_RUNTIME_READY) {
        return GS_ERROR_INVALID_STATE;
    }

    runtime->state = GS_RUNTIME_STOPPED;
    return GS_OK;
}

gs_runtime_state_t gs_runtime_get_state(const gs_runtime_t *runtime)
{
    if (runtime == 0) {
        return GS_RUNTIME_UNINITIALIZED;
    }

    return runtime->state;
}

const char *gs_status_string(gs_status_t status)
{
    switch (status) {
    case GS_OK:
        return "success";
    case GS_ERROR_INVALID_ARGUMENT:
        return "invalid argument";
    case GS_ERROR_INVALID_STATE:
        return "invalid runtime state";
    default:
        return "unknown status";
    }
}

const char *gs_version_string(void)
{
    return "0.1.0";
}

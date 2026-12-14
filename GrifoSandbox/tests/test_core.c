#include "grifo_sandbox/core.h"

#include <assert.h>
#include <stdio.h>

int main(void)
{
    gs_runtime_t runtime = {GS_RUNTIME_UNINITIALIZED};

    assert(gs_runtime_get_state(&runtime) == GS_RUNTIME_UNINITIALIZED);
    assert(gs_runtime_init(0) == GS_ERROR_INVALID_ARGUMENT);
    assert(gs_runtime_shutdown(0) == GS_ERROR_INVALID_ARGUMENT);

    assert(gs_runtime_init(&runtime) == GS_OK);
    assert(gs_runtime_get_state(&runtime) == GS_RUNTIME_READY);
    assert(gs_runtime_init(&runtime) == GS_ERROR_INVALID_STATE);

    assert(gs_runtime_shutdown(&runtime) == GS_OK);
    assert(gs_runtime_get_state(&runtime) == GS_RUNTIME_STOPPED);
    assert(gs_runtime_shutdown(&runtime) == GS_ERROR_INVALID_STATE);

    assert(gs_runtime_init(&runtime) == GS_OK);
    assert(gs_runtime_get_state(&runtime) == GS_RUNTIME_READY);
    assert(gs_runtime_shutdown(&runtime) == GS_OK);

    assert(gs_status_string(GS_OK) != 0);
    assert(gs_version_string() != 0);

    puts("test_core: all tests passed");
    return 0;
}

#include "grifo_sandbox/namespace.h"

#include <assert.h>
#include <stdio.h>

int main(void)
{
    gs_namespace_config_t empty = GS_NAMESPACE_CONFIG_INIT;
    gs_namespace_config_t supported = {
        GS_NAMESPACE_MOUNT | GS_NAMESPACE_NETWORK |
        GS_NAMESPACE_IPC | GS_NAMESPACE_UTS
    };
    gs_namespace_config_t invalid = { 0x80000000u };

    assert(gs_namespace_config_validate(&empty) == GS_NAMESPACE_OK);
    assert(gs_namespace_config_validate(&supported) == GS_NAMESPACE_OK);
    assert(gs_namespace_config_validate(&invalid) ==
           GS_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_namespace_enter(&empty) == GS_NAMESPACE_OK);
    assert(gs_namespace_enter(&invalid) ==
           GS_NAMESPACE_ERROR_INVALID_ARGUMENT);

    puts("test_namespace: configuration tests passed");
    return 0;
}

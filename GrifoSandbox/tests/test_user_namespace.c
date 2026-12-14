#include "grifo_sandbox/user_namespace.h"

#include <assert.h>
#include <stdint.h>
#include <stdio.h>

int main(void)
{
    gs_user_namespace_config_t valid = GS_USER_NAMESPACE_CONFIG_INIT;
    gs_user_namespace_config_t range = { 1000, 2000, 10, 1000, 3000, 10 };
    gs_user_namespace_config_t no_uid = { 0, 0, 0, 0, 0, 1 };
    gs_user_namespace_config_t uid_overflow = {
        UINT32_MAX, 0, 2, 0, 0, 1
    };
    gs_user_namespace_config_t gid_overflow = {
        0, 0, 1, 0, UINT32_MAX, 2
    };

    assert(gs_user_namespace_config_validate(&valid) == GS_USER_NAMESPACE_OK);
    assert(gs_user_namespace_config_validate(&range) == GS_USER_NAMESPACE_OK);
    assert(gs_user_namespace_config_validate(&no_uid) ==
           GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_user_namespace_config_validate(&uid_overflow) ==
           GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_user_namespace_config_validate(&gid_overflow) ==
           GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_user_namespace_config_validate(NULL) ==
           GS_USER_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_user_namespace_status_string(GS_USER_NAMESPACE_OK) != NULL);

    puts("test_user_namespace: validation tests passed");
    return 0;
}

#include "grifo_sandbox/resource.h"

#include <assert.h>
#include <errno.h>
#include <stdio.h>

int main(void)
{
    gs_resource_group_t group = GS_RESOURCE_GROUP_INIT;
    gs_resource_limits_t limits = {0, 0, 0};
    gs_resource_stats_t stats = {0};

    assert(gs_resource_group_create(NULL, "test", &group) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_create("/sys/fs/cgroup", "../escape", &group) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_create("/sys/fs/cgroup", "bad/name", &group) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_set_limits(&group, &limits) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_attach(&group, 0) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_kill(NULL) == GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_kill(&group) == GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_get_stats(&group, &stats) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_destroy(&group) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);

    puts("test_resource: argument tests passed");
    return 0;
}

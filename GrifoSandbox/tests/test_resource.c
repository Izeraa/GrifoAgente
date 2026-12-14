#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/resource.h"

#include <assert.h>
#include <errno.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>

static void test_cgroup_kill_if_delegated(void)
{
    const char *root = getenv("GRIFO_TEST_CGROUP_ROOT");
    gs_resource_group_t group = GS_RESOURCE_GROUP_INIT;
    int ready[2], status = 0;
    pid_t child;
    char byte = 'R';
    gs_resource_status_t kill_status;

    if (root == NULL || root[0] == '\0') {
        puts("SKIP cgroup.kill (set GRIFO_TEST_CGROUP_ROOT to a delegated cgroup-v2 directory)");
        return;
    }
    assert(gs_resource_group_create(root, "grifo_kill_test", &group) ==
           GS_RESOURCE_OK);
    assert(pipe(ready) == 0);
    child = fork();
    assert(child >= 0);
    if (child == 0) {
        close(ready[0]);
        if (write(ready[1], &byte, 1) != 1) _exit(2);
        close(ready[1]);
        for (;;) pause();
    }
    close(ready[1]);
    assert(read(ready[0], &byte, 1) == 1 && byte == 'R');
    close(ready[0]);
    assert(gs_resource_group_attach(&group, child) == GS_RESOURCE_OK);

    kill_status = gs_resource_group_kill(&group);
    if (kill_status == GS_RESOURCE_ERROR_UNSUPPORTED) {
        puts("SKIP cgroup.kill (kernel does not expose cgroup.kill)");
        assert(kill(child, SIGKILL) == 0);
    } else {
        assert(kill_status == GS_RESOURCE_OK);
    }
    {
        pid_t waited;
        do { waited = waitpid(child, &status, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == child);
    }
    assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGKILL);
    assert(gs_resource_group_destroy(&group) == GS_RESOURCE_OK);
}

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

    test_cgroup_kill_if_delegated();
    puts("test_resource: tests passed");
    return 0;
}

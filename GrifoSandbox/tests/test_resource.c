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
    assert(gs_resource_group_wait_empty(&group, 0) == GS_RESOURCE_ERROR_TIMEOUT);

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
    assert(gs_resource_group_wait_empty(&group, 1000) == GS_RESOURCE_OK);
    assert(gs_resource_group_destroy(&group) == GS_RESOURCE_OK);
}


typedef struct {
    pid_t pid;
    int command_fd;
    int reply_fd;
} test_worker_t;

static test_worker_t start_test_worker(void)
{
    int command[2], reply[2];
    test_worker_t worker;
    char byte = 0;

    assert(pipe(command) == 0);
    assert(pipe(reply) == 0);
    worker.pid = fork();
    assert(worker.pid >= 0);
    if (worker.pid == 0) {
        close(command[1]);
        close(reply[0]);
        for (;;) {
            ssize_t amount;
            do { amount = read(command[0], &byte, 1); }
            while (amount < 0 && errno == EINTR);
            if (amount != 1) _exit(10);
            if (byte == 'Q') _exit(0);
            if (write(reply[1], &byte, 1) != 1) _exit(11);
        }
    }
    close(command[0]);
    close(reply[1]);
    worker.command_fd = command[1];
    worker.reply_fd = reply[0];
    return worker;
}

static void worker_ping(test_worker_t *worker)
{
    char sent = 'P', received = 0;
    assert(write(worker->command_fd, &sent, 1) == 1);
    assert(read(worker->reply_fd, &received, 1) == 1);
    assert(received == sent);
}

static void worker_stop(test_worker_t *worker)
{
    int status = 0;
    char quit = 'Q';
    pid_t waited;
    assert(write(worker->command_fd, &quit, 1) == 1);
    do { waited = waitpid(worker->pid, &status, 0); }
    while (waited < 0 && errno == EINTR);
    assert(waited == worker->pid);
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
    close(worker->command_fd);
    close(worker->reply_fd);
}

static void test_cgroup_kill_isolation_if_delegated(void)
{
    const char *root = getenv("GRIFO_TEST_CGROUP_ROOT");
    gs_resource_group_t group_a = GS_RESOURCE_GROUP_INIT;
    gs_resource_group_t group_b = GS_RESOURCE_GROUP_INIT;
    test_worker_t worker_a, worker_b;
    char name_a[64], name_b[64];
    int status = 0;
    pid_t waited;
    gs_resource_status_t result;

    if (root == NULL || root[0] == '\0') {
        puts("SKIP cgroup isolation (set GRIFO_TEST_CGROUP_ROOT to a delegated cgroup-v2 directory)");
        return;
    }

    (void)snprintf(name_a, sizeof(name_a), "grifo_iso_a_%ld", (long)getpid());
    (void)snprintf(name_b, sizeof(name_b), "grifo_iso_b_%ld", (long)getpid());
    assert(gs_resource_group_create(root, name_a, &group_a) == GS_RESOURCE_OK);
    assert(gs_resource_group_create(root, name_b, &group_b) == GS_RESOURCE_OK);

    worker_a = start_test_worker();
    worker_b = start_test_worker();
    worker_ping(&worker_a);
    worker_ping(&worker_b);
    assert(gs_resource_group_attach(&group_a, worker_a.pid) == GS_RESOURCE_OK);
    assert(gs_resource_group_attach(&group_b, worker_b.pid) == GS_RESOURCE_OK);
    assert(gs_resource_group_wait_empty(&group_a, 0) == GS_RESOURCE_ERROR_TIMEOUT);
    assert(gs_resource_group_wait_empty(&group_b, 0) == GS_RESOURCE_ERROR_TIMEOUT);

    result = gs_resource_group_kill(&group_a);
    if (result == GS_RESOURCE_ERROR_UNSUPPORTED) {
        puts("SKIP cgroup isolation (cgroup.kill is unavailable)");
        worker_stop(&worker_a);
        worker_stop(&worker_b);
    } else {
        assert(result == GS_RESOURCE_OK);
        do { waited = waitpid(worker_a.pid, &status, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == worker_a.pid);
        assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGKILL);
        assert(gs_resource_group_wait_empty(&group_a, 1000) == GS_RESOURCE_OK);

        /* Group B must remain responsive after group A was killed. */
        worker_ping(&worker_b);
        worker_stop(&worker_b);
    }

    assert(gs_resource_group_wait_empty(&group_a, 1000) == GS_RESOURCE_OK);
    assert(gs_resource_group_wait_empty(&group_b, 1000) == GS_RESOURCE_OK);
    assert(gs_resource_group_destroy(&group_a) == GS_RESOURCE_OK);
    assert(gs_resource_group_destroy(&group_b) == GS_RESOURCE_OK);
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
    assert(gs_resource_group_wait_empty(&group, 0) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);
    assert(gs_resource_group_destroy(&group) ==
           GS_RESOURCE_ERROR_INVALID_ARGUMENT);

    test_cgroup_kill_if_delegated();
    test_cgroup_kill_isolation_if_delegated();
    puts("test_resource: tests passed");
    return 0;
}

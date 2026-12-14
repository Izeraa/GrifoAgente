#define _GNU_SOURCE
#include "grifo_sandbox/process.h"

#include <assert.h>
#include <errno.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

static int user_namespaces_available(void)
{
    pid_t pid = fork();
    int status;

    if (pid < 0) return -1;
    if (pid == 0) {
        if (unshare(CLONE_NEWUSER) == 0) _exit(0);
        _exit((errno == EPERM || errno == EACCES) ? 77 : 1);
    }

    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) return -1;
    }
    if (!WIFEXITED(status)) return -1;
    if (WEXITSTATUS(status) == 0) return 1;
    if (WEXITSTATUS(status) == 77) return 0;
    return -1;
}

int main(void)
{
    const char *argv[] = { "/usr/bin/id", "-u", NULL };
    gs_process_spec_t spec = { argv, NULL, 5000, 1024 };
    gs_process_result_t result = {0};
    gs_namespace_config_t namespaces = GS_NAMESPACE_CONFIG_INIT;
    gs_user_namespace_config_t user_namespace = {
        0, (uint32_t)geteuid(), 1,
        0, (uint32_t)getegid(), 1
    };
    int available = user_namespaces_available();
    gs_process_status_t status;

    if (available == 0) {
        puts("test_user_namespace_integration: SKIP (user namespaces denied by host policy)");
        return 0;
    }
    if (available < 0) {
        fputs("test_user_namespace_integration: preflight failed unexpectedly\n", stderr);
        return 1;
    }

    status = gs_process_run_with_user_namespace(
        &spec, NULL, &namespaces, &user_namespace, &result);
    if (status != GS_PROCESS_OK) {
        fprintf(stderr, "user namespace execution failed: %s\n",
                gs_process_status_string(status));
        return 1;
    }

    assert(result.exit_code == 0);
    assert(strcmp(result.stdout_data, "0\n") == 0);
    assert(result.stderr_size == 0);
    gs_process_result_free(&result);

    puts("test_user_namespace_integration: namespace mapping and exec passed");
    return 0;
}

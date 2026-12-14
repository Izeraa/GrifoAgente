#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/pid_manager.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

int main(void)
{
    gs_pid_config_t config = GS_PID_CONFIG_INIT;
    gs_pid_result_t result;
    const char *ok[] = { "/bin/sh", "-c", "exit 7", NULL };
    const char *missing[] = { "/definitely/not/a/grifo-command", NULL };
    const char *orphan[] = { "/bin/sh", "-c", "sleep 30 & exit 0", NULL };

    assert(gs_pid_manager_supervise(NULL, &config, &result) ==
           GS_PID_ERROR_INVALID_ARGUMENT);
    assert(gs_pid_manager_supervise(ok, NULL, &result) ==
           GS_PID_ERROR_INVALID_ARGUMENT);
    assert(gs_pid_manager_supervise(ok, &config, NULL) ==
           GS_PID_ERROR_INVALID_ARGUMENT);

    assert(gs_pid_manager_supervise(ok, &config, &result) == GS_PID_OK);
    assert(result.workload_pid > 0);
    assert(result.exit_code == 7);
    assert(result.term_signal == 0);
    assert(result.interrupted == 0);
    assert(result.descendants_reaped == 1);

    config.shutdown_grace_ms = 50;
    assert(gs_pid_manager_supervise(orphan, &config, &result) == GS_PID_OK);
    assert(result.exit_code == 0);
    assert(result.descendants_reaped == 1);

    assert(gs_pid_manager_supervise(missing, &config, &result) == GS_PID_OK);
    assert(result.exit_code == 127);
    assert(result.descendants_reaped == 1);

    puts("test_pid_manager: all tests passed");
    return 0;
}

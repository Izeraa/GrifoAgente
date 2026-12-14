#include "grifo_sandbox/process.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

int main(void)
{
    gs_process_result_t result = {0};
    gs_resource_group_t inactive_group = GS_RESOURCE_GROUP_INIT;
    const char *echo[] = {"/bin/echo", "Grifo Sandbox", NULL};
    const char *both[] = {"/bin/sh", "-c",
                          "printf out; printf err >&2; exit 7", NULL};
    const char *sleep_cmd[] = {"/bin/sh", "-c", "sleep 2", NULL};
    const char *closed_pipes_sleep[] = {"/bin/sh", "-c", "exec 1>&- 2>&-; sleep 2", NULL};
    const char *large[] = {"/bin/sh", "-c", "printf 1234567890", NULL};
    gs_process_spec_t spec = {echo, NULL, 0, 0};

    assert(gs_process_run(NULL, &result) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run(&spec, NULL) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_in_group(&spec, NULL, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_in_group(&spec, &inactive_group, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);

    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 0 && result.term_signal == 0);
    assert(strcmp(result.stdout_data, "Grifo Sandbox\n") == 0);
    assert(result.stderr_size == 0);
    assert(!result.timed_out && !result.output_truncated);
    gs_process_result_free(&result);

    spec.argv = both;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 7);
    assert(strcmp(result.stdout_data, "out") == 0);
    assert(strcmp(result.stderr_data, "err") == 0);
    gs_process_result_free(&result);

    spec.argv = large;
    spec.max_output_bytes = 5;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.stdout_size == 5);
    assert(strcmp(result.stdout_data, "12345") == 0);
    assert(result.output_truncated);
    gs_process_result_free(&result);

    spec.argv = sleep_cmd;
    spec.max_output_bytes = 0;
    spec.timeout_ms = 100;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.timed_out);
    assert(result.term_signal != 0);
    gs_process_result_free(&result);

    spec.argv = closed_pipes_sleep;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.timed_out);
    gs_process_result_free(&result);

    puts("test_process: all tests passed");
    return 0;
}

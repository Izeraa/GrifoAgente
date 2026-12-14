#include "grifo_sandbox/process.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
int main(void)
{
    gs_process_result_t result = {0};
    const char *echo[] = {"/bin/echo", "Grifo Sandbox", NULL};
    const char *both[] = {"/bin/sh", "-c", "printf out; printf err >&2; exit 7", NULL};
    gs_process_spec_t spec = {echo, NULL};
    assert(gs_process_run(NULL, &result) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run(&spec, NULL) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 0 && result.term_signal == 0);
    assert(strcmp(result.stdout_data, "Grifo Sandbox\n") == 0);
    assert(result.stderr_size == 0);
    gs_process_result_free(&result);
    spec.argv = both;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 7);
    assert(strcmp(result.stdout_data, "out") == 0);
    assert(strcmp(result.stderr_data, "err") == 0);
    gs_process_result_free(&result);
    puts("test_process: all tests passed");
    return 0;
}

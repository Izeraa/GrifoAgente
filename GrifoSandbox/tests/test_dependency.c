#define _POSIX_C_SOURCE 200809L

#include "grifo_sandbox/dependency.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(int argc, char **argv)
{
    char database_path[] = "/tmp/grifo-dependency-test-XXXXXX";
    int temporary_fd;
    gs_dependency_manager_t manager = {0};
    gs_dependency_scan_result_t scan;
    int64_t evidence_count = 0;

    assert(argc == 1);
    temporary_fd = mkstemp(database_path);
    assert(temporary_fd >= 0);
    close(temporary_fd);
    assert(unlink(database_path) == 0);

    assert(gs_dependency_manager_open(&manager, database_path) == 0);
    assert(gs_dependency_add_requirement(&manager, "PROGRAM", "test-program",
                                         "libexample.so.1", ">=1", "HOST", 1) == 0);
    assert(gs_dependency_add_requirement(&manager, "PROGRAM", "test-program",
                                         "optional-plugin.so", NULL,
                                         "OPTIONAL", 0) == 0);

    assert(gs_dependency_scan_elf(&manager, argv[0], "PROGRAM",
                                  "test-binary", &scan) == 0);
    assert(scan.status == GS_DEP_UNKNOWN);
    assert(scan.discovered_count > 0);
    assert(gs_dependency_evidence_count(&manager, &evidence_count) == 0);
    assert(evidence_count >= (int64_t)scan.discovered_count + 2);

    assert(gs_dependency_scan_elf(&manager, "/etc/passwd", "PROGRAM",
                                  "not-elf", &scan) != 0);
    assert(gs_dependency_manager_open(NULL, database_path) != 0);
    assert(gs_dependency_status_string(GS_DEP_UNKNOWN)[0] == 'U');

    gs_dependency_manager_close(&manager);
    assert(manager.database == NULL);
    assert(unlink(database_path) == 0);

    puts("test_dependency: all tests passed");
    return 0;
}

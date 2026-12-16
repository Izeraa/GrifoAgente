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
    {
        gs_dependency_compatibility_result_t compatibility;
        assert(gs_dependency_add_requirement(&manager, "PROGRAM", "test-binary",
                                             "libgrifo-definitely-missing.so.999",
                                             NULL, "HOST", 1) == 0);
        assert(gs_dependency_check_host(&manager, "PROGRAM", "test-binary",
                                        argv[0], &compatibility) == 0);
        assert(compatibility.status == GS_DEP_UNKNOWN);
        assert(compatibility.checked_count >= scan.discovered_count);
        assert(compatibility.present_count > 0);
        assert(compatibility.missing_count == 0);
        assert(compatibility.unresolved_count >= 1);
        assert(gs_dependency_add_requirement(&manager, "PROGRAM", "missing-loader",
                                             "/grifo-test/missing/ld-linux-x86-64.so.2",
                                             NULL, "HOST", 1) == 0);
        assert(gs_dependency_check_host(&manager, "PROGRAM", "missing-loader",
                                        "/tmp/missing-loader", &compatibility) == 0);
        assert(compatibility.status == GS_DEP_MISSING);
        assert(compatibility.missing_count == 1);
    }
    {
        const char *extra_paths[] = {
            "/lib/x86_64-linux-gnu",
            "/usr/lib/x86_64-linux-gnu"
        };
        gs_dependency_library_resolution_result_t resolution;
        assert(gs_dependency_add_requirement(&manager, "PROGRAM", "resolver-test",
                                             "libc.so.6", NULL, "HOST", 1) == 0);
        assert(gs_dependency_add_requirement(&manager, "PROGRAM", "resolver-test",
                                             "libgrifo-no-such-library.so.999",
                                             NULL, "HOST", 1) == 0);
        assert(gs_dependency_resolve_libraries(&manager, "PROGRAM",
                                               "resolver-test", argv[0],
                                               extra_paths, 2,
                                               &resolution) == 0);
        assert(resolution.status == GS_DEP_UNKNOWN);
        assert(resolution.checked_count == 2);
        assert(resolution.resolved_count >= 1);
        assert(resolution.unresolved_count >= 1);
        assert(resolution.incompatible_count == 0);
    }
    {
        const char *tree_paths[] = {
            "/lib/x86_64-linux-gnu",
            "/usr/lib/x86_64-linux-gnu",
            "/lib64",
            "/usr/lib64"
        };
        gs_dependency_tree_result_t tree;
        int64_t persisted_nodes = 0;
        int64_t persisted_edges = 0;
        assert(gs_dependency_build_tree(&manager, "PROGRAM", "tree-test",
                                        argv[0], tree_paths, 4, &tree) == 0);
        assert(tree.graph_id > 0);
        assert(tree.status == GS_DEP_UNKNOWN);
        assert(tree.node_count >= 2);
        assert(tree.edge_count >= 1);
        assert(gs_dependency_tree_get_counts(&manager, tree.graph_id,
                                             &persisted_nodes,
                                             &persisted_edges) == 0);
        assert(persisted_nodes == (int64_t)tree.node_count);
        assert(persisted_edges == (int64_t)tree.edge_count);
    }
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

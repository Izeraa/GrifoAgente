#define _GNU_SOURCE
#include "grifo_sandbox/filesystem.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

int main(void)
{
    gs_filesystem_mount_t mounts[] = {
        { GS_FILESYSTEM_MOUNT_BIND, "/srv/grifo/input", "input", 0, 0 },
        { GS_FILESYSTEM_MOUNT_TMPFS, NULL, "tmp", 16u * 1024u * 1024u, 0 }
    };
    gs_filesystem_config_t config = {
        "/var/lib/grifo/sessions/job-1", "workspace", mounts, 2, 0
    };
    gs_filesystem_root_t root = GS_FILESYSTEM_ROOT_INIT;
    char directory[] = "/tmp/grifo-filesystem-test-XXXXXX";
    char real_path[512], symlink_path[512], nested_path[512];
    char intermediate_path[512], created_path[512], source_path[512];
    char other_root_path[512];
    int directory_fd = -1, source_fd = -1;
    gs_filesystem_mount_state_t mount_state = GS_FILESYSTEM_MOUNT_STATE_INIT;

    assert(gs_filesystem_config_validate(&config) == GS_FILESYSTEM_OK);
    config.mount_proc = 2;
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    config.mount_proc = 0;

    /* A private procfs owns /proc; reject overlapping mounts and cwd paths. */
    config.mount_proc = 1;
    config.working_directory = "proc";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    config.working_directory = "proc/self";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    config.working_directory = "workspace";
    mounts[0].destination = "proc";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    mounts[0].destination = "proc/self";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    mounts[0].destination = "input";
    config.mount_proc = 0;
    assert(gs_filesystem_config_validate(&config) == GS_FILESYSTEM_OK);

    /* Empty mount plans need no mount privilege and still exercise state. */
    {
        gs_filesystem_config_t empty_config = config;
        empty_config.mount_count = 0;
        assert(mkdtemp(directory) != NULL);
        assert(snprintf(real_path, sizeof(real_path), "%s/root", directory) > 0);
        assert(mkdir(real_path, 0700) == 0);
        assert(gs_filesystem_root_open(real_path, &root) == GS_FILESYSTEM_OK);
        assert(gs_filesystem_apply_mounts(&root, &empty_config,
                                          &mount_state) == GS_FILESYSTEM_OK);
        assert(mount_state.active && mount_state.mounted_count == 0);
        assert(gs_filesystem_unmount_all(&mount_state) == GS_FILESYSTEM_OK);
        gs_filesystem_root_close(&root);
        assert(rmdir(real_path) == 0);
        assert(rmdir(directory) == 0);
        strcpy(directory, "/tmp/grifo-filesystem-test-XXXXXX");
    }
    assert(gs_filesystem_config_validate(NULL) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);

    config.rootfs_path = "/";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.rootfs_path = "/var/lib/grifo/sessions/job-1";

    config.working_directory = "../host";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.working_directory = GS_FILESYSTEM_OLD_ROOT_DIRECTORY;
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.working_directory = "workspace";

    mounts[0].destination = "../escape";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    mounts[0].destination = GS_FILESYSTEM_OLD_ROOT_DIRECTORY "/nested";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    mounts[0].destination = "input";

    mounts[0].source = "/srv/grifo/../etc";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    mounts[0].source = "/srv/grifo/input";

    mounts[1].size_limit_bytes = 0;
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);
    mounts[1].size_limit_bytes = 16u * 1024u * 1024u;

    mounts[1].destination = "input";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_DUPLICATE_DESTINATION);
    mounts[1].destination = "tmp";

    mounts[0].flags = 1u << 7;
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSUPPORTED_MOUNT);
    mounts[0].flags = GS_FILESYSTEM_MOUNT_READ_WRITE;
    assert(gs_filesystem_config_validate(&config) == GS_FILESYSTEM_OK);

    config.mount_count = GS_FILESYSTEM_MAX_MOUNTS + 1u;
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_LIMIT_EXCEEDED);
    config.mount_count = 2;

    assert(mkdtemp(directory) != NULL);
    assert(snprintf(real_path, sizeof(real_path), "%s/real", directory) > 0);
    assert(snprintf(symlink_path, sizeof(symlink_path), "%s/link", directory) > 0);
    assert(snprintf(nested_path, sizeof(nested_path), "%s/real/session", directory) > 0);
    assert(snprintf(intermediate_path, sizeof(intermediate_path), "%s/link/session", directory) > 0);
    assert(snprintf(created_path, sizeof(created_path), "%s/real/new/workspace", directory) > 0);
    assert(snprintf(source_path, sizeof(source_path), "%s/real", directory) > 0);
    assert(snprintf(other_root_path, sizeof(other_root_path), "%s/other", directory) > 0);
    assert(mkdir(real_path, 0700) == 0);
    assert(mkdir(other_root_path, 0700) == 0);
    assert(mkdir(nested_path, 0700) == 0);
    assert(symlink(real_path, symlink_path) == 0);

    assert(gs_filesystem_root_open(nested_path, &root) == GS_FILESYSTEM_OK);
    assert(root.active && root.root_fd >= 0);
    gs_filesystem_root_close(&root);
    assert(!root.active && root.root_fd == -1);

    /* A symlink in any absolute path component must not be followed. */
    assert(gs_filesystem_root_open(symlink_path, &root) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(!root.active && root.root_fd == -1);
    assert(gs_filesystem_root_open(intermediate_path, &root) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(!root.active && root.root_fd == -1);

    /* Open and create root-relative directories without following symlinks. */
    assert(gs_filesystem_root_open(real_path, &root) == GS_FILESYSTEM_OK);
    /* A root handle cannot be paired with a different configured path. */
    config.rootfs_path = other_root_path;
    assert(gs_filesystem_pivot_root(&root, &config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.rootfs_path = "/var/lib/grifo/sessions/job-1";

    /* The pivot helper owns a reserved put_old directory and never reuses
       an existing path supplied by the rootfs author. */
    assert(gs_filesystem_prepare_pivot_root(&root) == GS_FILESYSTEM_OK);
    assert(gs_filesystem_prepare_pivot_root(&root) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    assert(gs_filesystem_cleanup_pivot_root(&root) == GS_FILESYSTEM_OK);
    assert(gs_filesystem_cleanup_pivot_root(&root) == GS_FILESYSTEM_OK);

    assert(gs_filesystem_root_open_directory(&root, "new/workspace", 1,
                                              0700, &directory_fd) ==
           GS_FILESYSTEM_OK);
    assert(directory_fd >= 0);
    assert(close(directory_fd) == 0);
    assert(access(created_path, F_OK) == 0);

    assert(gs_filesystem_root_open_directory(&root, "missing/path", 0,
                                              0700, &directory_fd) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(directory_fd == -1);
    assert(gs_filesystem_root_open_directory(&root, "../escape", 1,
                                              0700, &directory_fd) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    assert(gs_filesystem_root_open_directory(&root, "link/session", 0,
                                              0700, &directory_fd) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(directory_fd == -1);

    /* Bind sources are opened as pinned directory descriptors, not paths. */
    assert(gs_filesystem_open_bind_source(source_path, &source_fd) ==
           GS_FILESYSTEM_OK);
    assert(source_fd >= 0);
    assert(close(source_fd) == 0);
    source_fd = -1;
    assert(gs_filesystem_open_bind_source(symlink_path, &source_fd) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(source_fd == -1);

    gs_filesystem_root_close(&root);
    assert(gs_filesystem_root_open(directory, NULL) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);

    assert(unlink(symlink_path) == 0);
    assert(rmdir(created_path) == 0);
    {
        char created_parent[512];
        assert(snprintf(created_parent, sizeof(created_parent),
                        "%s/real/new", directory) > 0);
        assert(rmdir(created_parent) == 0);
    }
    assert(rmdir(nested_path) == 0);
    assert(rmdir(other_root_path) == 0);
    assert(rmdir(real_path) == 0);
    assert(rmdir(directory) == 0);

    puts("test_filesystem: validation and descriptor traversal tests passed");
    return 0;
}

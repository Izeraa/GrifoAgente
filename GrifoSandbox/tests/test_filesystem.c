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
        "/var/lib/grifo/sessions/job-1", "workspace", mounts, 2
    };
    gs_filesystem_root_t root = GS_FILESYSTEM_ROOT_INIT;
    char directory[] = "/tmp/grifo-filesystem-test-XXXXXX";
    char real_path[512], symlink_path[512], nested_path[512], intermediate_path[512];

    assert(gs_filesystem_config_validate(&config) == GS_FILESYSTEM_OK);
    assert(gs_filesystem_config_validate(NULL) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);

    config.rootfs_path = "/";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.rootfs_path = "/var/lib/grifo/sessions/job-1";

    config.working_directory = "../host";
    assert(gs_filesystem_config_validate(&config) ==
           GS_FILESYSTEM_ERROR_UNSAFE_PATH);
    config.working_directory = "workspace";

    mounts[0].destination = "../escape";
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
    assert(mkdir(real_path, 0700) == 0);
    assert(mkdir(nested_path, 0700) == 0);
    assert(symlink(real_path, symlink_path) == 0);

    assert(gs_filesystem_root_open(nested_path, &root) == GS_FILESYSTEM_OK);
    assert(root.active && root.root_fd >= 0);
    gs_filesystem_root_close(&root);
    assert(!root.active && root.root_fd == -1);

    /* A symlink in any path component must not be followed. */
    assert(gs_filesystem_root_open(symlink_path, &root) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(!root.active && root.root_fd == -1);
    assert(gs_filesystem_root_open(intermediate_path, &root) ==
           GS_FILESYSTEM_ERROR_SYSTEM);
    assert(!root.active && root.root_fd == -1);

    assert(gs_filesystem_root_open(directory, NULL) ==
           GS_FILESYSTEM_ERROR_INVALID_ARGUMENT);

    assert(unlink(symlink_path) == 0);
    assert(rmdir(nested_path) == 0);
    assert(rmdir(real_path) == 0);
    assert(rmdir(directory) == 0);

    puts("test_filesystem: configuration and root handle tests passed");
    return 0;
}

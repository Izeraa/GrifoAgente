#include "grifo_sandbox/filesystem.h"

#include <assert.h>
#include <stdio.h>

int main(void)
{
    gs_filesystem_mount_t mounts[] = {
        { GS_FILESYSTEM_MOUNT_BIND, "/srv/grifo/input", "input", 0, 0 },
        { GS_FILESYSTEM_MOUNT_TMPFS, NULL, "tmp", 16u * 1024u * 1024u, 0 }
    };
    gs_filesystem_config_t config = {
        "/var/lib/grifo/sessions/job-1", "workspace", mounts, 2
    };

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

    puts("test_filesystem: configuration tests passed");
    return 0;
}

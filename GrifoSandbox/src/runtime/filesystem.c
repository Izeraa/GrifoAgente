#define _GNU_SOURCE
#include "grifo_sandbox/filesystem.h"

#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int path_length_valid(const char *path)
{
    return path != NULL && path[0] != '\0' &&
           strlen(path) <= GS_FILESYSTEM_MAX_PATH_LENGTH;
}

static int absolute_path_is_safe(const char *path)
{
    const char *component;
    if (!path_length_valid(path) || path[0] != '/' || path[1] == '\0')
        return 0;

    component = path + 1;
    while (*component != '\0') {
        const char *end = strchr(component, '/');
        size_t length = end == NULL ? strlen(component)
                                    : (size_t)(end - component);
        if (length == 0 ||
            (length == 1 && component[0] == '.') ||
            (length == 2 && component[0] == '.' && component[1] == '.'))
            return 0;
        if (end == NULL) return 1;
        component = end + 1;
    }
    return 0;
}

static int relative_path_is_safe(const char *path, int allow_empty)
{
    const char *component;
    if (path == NULL) return allow_empty;
    if (path[0] == '\0') return allow_empty;
    if (!path_length_valid(path) || path[0] == '/') return 0;

    component = path;
    while (*component != '\0') {
        const char *end = strchr(component, '/');
        size_t length = end == NULL ? strlen(component)
                                    : (size_t)(end - component);
        if (length == 0 ||
            (length == 1 && component[0] == '.') ||
            (length == 2 && component[0] == '.' && component[1] == '.'))
            return 0;
        if (end == NULL) return 1;
        component = end + 1;
    }
    return 0;
}

gs_filesystem_status_t gs_filesystem_config_validate(
    const gs_filesystem_config_t *config)
{
    size_t i, j;

    if (config == NULL || config->rootfs_path == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (!absolute_path_is_safe(config->rootfs_path) ||
        !relative_path_is_safe(config->working_directory, 1))
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;
    if (config->mount_count > GS_FILESYSTEM_MAX_MOUNTS)
        return GS_FILESYSTEM_ERROR_LIMIT_EXCEEDED;
    if (config->mount_count != 0 && config->mounts == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;

    for (i = 0; i < config->mount_count; ++i) {
        const gs_filesystem_mount_t *mount = &config->mounts[i];

        if (mount->destination == NULL)
            return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
        if (!relative_path_is_safe(mount->destination, 0))
            return GS_FILESYSTEM_ERROR_UNSAFE_PATH;
        if ((mount->flags & ~GS_FILESYSTEM_MOUNT_SUPPORTED_FLAGS) != 0)
            return GS_FILESYSTEM_ERROR_UNSUPPORTED_MOUNT;

        switch (mount->type) {
        case GS_FILESYSTEM_MOUNT_BIND:
            if (mount->source == NULL || mount->size_limit_bytes != 0)
                return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
            if (!absolute_path_is_safe(mount->source))
                return GS_FILESYSTEM_ERROR_UNSAFE_PATH;
            break;
        case GS_FILESYSTEM_MOUNT_TMPFS:
            if (mount->source != NULL || mount->size_limit_bytes == 0 ||
                mount->flags != 0)
                return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
            break;
        default:
            return GS_FILESYSTEM_ERROR_UNSUPPORTED_MOUNT;
        }

        for (j = 0; j < i; ++j) {
            if (strcmp(mount->destination,
                       config->mounts[j].destination) == 0)
                return GS_FILESYSTEM_ERROR_DUPLICATE_DESTINATION;
        }
    }

    return GS_FILESYSTEM_OK;
}

gs_filesystem_status_t gs_filesystem_root_open(
    const char *rootfs_path, gs_filesystem_root_t *root)
{
#ifdef __linux__
    char *path_copy;
    char *component;
    int current_fd;

    if (root == NULL || !absolute_path_is_safe(rootfs_path))
        return rootfs_path == NULL || root == NULL
                   ? GS_FILESYSTEM_ERROR_INVALID_ARGUMENT
                   : GS_FILESYSTEM_ERROR_UNSAFE_PATH;

    root->root_fd = -1;
    root->active = 0;

    path_copy = strdup(rootfs_path + 1);
    if (path_copy == NULL) return GS_FILESYSTEM_ERROR_SYSTEM;

    current_fd = open("/", O_PATH | O_DIRECTORY | O_CLOEXEC);
    if (current_fd < 0) {
        free(path_copy);
        return GS_FILESYSTEM_ERROR_SYSTEM;
    }

    component = path_copy;
    while (component != NULL) {
        char *next = strchr(component, '/');
        int next_fd;

        if (next != NULL) *next = '\0';
        next_fd = openat(current_fd, component,
                         O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (next_fd < 0) {
            (void)close(current_fd);
            free(path_copy);
            return GS_FILESYSTEM_ERROR_SYSTEM;
        }

        (void)close(current_fd);
        current_fd = next_fd;
        component = next == NULL ? NULL : next + 1;
    }

    free(path_copy);
    root->root_fd = current_fd;
    root->active = 1;
    return GS_FILESYSTEM_OK;
#else
    (void)rootfs_path;
    (void)root;
    return GS_FILESYSTEM_ERROR_SYSTEM;
#endif
}

void gs_filesystem_root_close(gs_filesystem_root_t *root)
{
    if (root == NULL) return;
    if (root->active && root->root_fd >= 0)
        (void)close(root->root_fd);
    root->root_fd = -1;
    root->active = 0;
}

const char *gs_filesystem_status_string(gs_filesystem_status_t status)
{
    switch (status) {
    case GS_FILESYSTEM_OK: return "success";
    case GS_FILESYSTEM_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_FILESYSTEM_ERROR_UNSAFE_PATH: return "unsafe filesystem path";
    case GS_FILESYSTEM_ERROR_DUPLICATE_DESTINATION:
        return "duplicate mount destination";
    case GS_FILESYSTEM_ERROR_UNSUPPORTED_MOUNT:
        return "unsupported mount type or flags";
    case GS_FILESYSTEM_ERROR_LIMIT_EXCEEDED:
        return "filesystem plan limit exceeded";
    case GS_FILESYSTEM_ERROR_SYSTEM:
        return "filesystem system call failed";
    default: return "unknown filesystem status";
    }
}

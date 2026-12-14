#define _GNU_SOURCE
#include "grifo_sandbox/filesystem.h"

#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdio.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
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

static int path_uses_old_root_name(const char *path)
{
    size_t reserved_length = sizeof(GS_FILESYSTEM_OLD_ROOT_DIRECTORY) - 1u;
    return path != NULL &&
           strncmp(path, GS_FILESYSTEM_OLD_ROOT_DIRECTORY,
                   reserved_length) == 0 &&
           (path[reserved_length] == '\0' ||
            path[reserved_length] == '/');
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

static int path_is_proc_subtree(const char *path)
{
    return path != NULL &&
           (strcmp(path, "proc") == 0 || strncmp(path, "proc/", 5) == 0);
}

static int open_absolute_directory(const char *path)
{
    char *path_copy;
    char *component;
    int current_fd;

    if (!absolute_path_is_safe(path)) {
        errno = EINVAL;
        return -1;
    }

    path_copy = strdup(path + 1);
    if (path_copy == NULL) return -1;

    current_fd = open("/", O_PATH | O_DIRECTORY | O_CLOEXEC);
    if (current_fd < 0) {
        free(path_copy);
        return -1;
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
            return -1;
        }

        (void)close(current_fd);
        current_fd = next_fd;
        component = next == NULL ? NULL : next + 1;
    }

    free(path_copy);
    return current_fd;
}

static int open_relative_directory(int base_fd, const char *path,
                                   int create_missing, unsigned int mode)
{
    char *path_copy;
    char *component;
    int current_fd;

    if (!relative_path_is_safe(path, 0)) {
        errno = EINVAL;
        return -1;
    }

    path_copy = strdup(path);
    if (path_copy == NULL) return -1;

    current_fd = fcntl(base_fd, F_DUPFD_CLOEXEC, 0);
    if (current_fd < 0) {
        free(path_copy);
        return -1;
    }

    component = path_copy;
    while (component != NULL) {
        char *next = strchr(component, '/');
        int next_fd;

        if (next != NULL) *next = '\0';
        next_fd = openat(current_fd, component,
                         O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (next_fd < 0 && errno == ENOENT && create_missing) {
            if (mkdirat(current_fd, component, (mode_t)mode) != 0 &&
                errno != EEXIST) {
                (void)close(current_fd);
                free(path_copy);
                return -1;
            }
            next_fd = openat(current_fd, component,
                             O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        }
        if (next_fd < 0) {
            (void)close(current_fd);
            free(path_copy);
            return -1;
        }

        (void)close(current_fd);
        current_fd = next_fd;
        component = next == NULL ? NULL : next + 1;
    }

    free(path_copy);
    return current_fd;
}

gs_filesystem_status_t gs_filesystem_config_validate(
    const gs_filesystem_config_t *config)
{
    size_t i, j;

    if (config == NULL || config->rootfs_path == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (config->mount_proc != 0 && config->mount_proc != 1)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (!absolute_path_is_safe(config->rootfs_path) ||
        !relative_path_is_safe(config->working_directory, 1) ||
        path_uses_old_root_name(config->working_directory))
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;
    /* procfs owns this subtree when requested; avoid hidden mounts/cwds. */
    if (config->mount_proc &&
        path_is_proc_subtree(config->working_directory))
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (config->mount_count > GS_FILESYSTEM_MAX_MOUNTS)
        return GS_FILESYSTEM_ERROR_LIMIT_EXCEEDED;
    if (config->mount_count != 0 && config->mounts == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;

    for (i = 0; i < config->mount_count; ++i) {
        const gs_filesystem_mount_t *mount = &config->mounts[i];

        if (mount->destination == NULL)
            return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
        if (!relative_path_is_safe(mount->destination, 0) ||
            path_uses_old_root_name(mount->destination))
            return GS_FILESYSTEM_ERROR_UNSAFE_PATH;
        if (config->mount_proc && path_is_proc_subtree(mount->destination))
            return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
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
    int fd;

    if (root == NULL || rootfs_path == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (!absolute_path_is_safe(rootfs_path))
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;

    root->root_fd = -1;
    root->active = 0;
    fd = open_absolute_directory(rootfs_path);
    if (fd < 0) return GS_FILESYSTEM_ERROR_SYSTEM;

    root->root_fd = fd;
    root->active = 1;
    return GS_FILESYSTEM_OK;
}

gs_filesystem_status_t gs_filesystem_root_open_directory(
    const gs_filesystem_root_t *root, const char *relative_path,
    int create_missing, unsigned int mode, int *directory_fd)
{
    int fd;

    if (root == NULL || !root->active || root->root_fd < 0 ||
        relative_path == NULL || directory_fd == NULL ||
        (create_missing != 0 && create_missing != 1))
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    *directory_fd = -1;
    if (!relative_path_is_safe(relative_path, 0))
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;

    fd = open_relative_directory(root->root_fd, relative_path,
                                 create_missing, mode);
    if (fd < 0) return GS_FILESYSTEM_ERROR_SYSTEM;
    *directory_fd = fd;
    return GS_FILESYSTEM_OK;
}

gs_filesystem_status_t gs_filesystem_open_bind_source(
    const char *source_path, int *source_fd)
{
    int fd;

    if (source_path == NULL || source_fd == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    *source_fd = -1;
    if (!absolute_path_is_safe(source_path))
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;

    fd = open_absolute_directory(source_path);
    if (fd < 0) return GS_FILESYSTEM_ERROR_SYSTEM;
    *source_fd = fd;
    return GS_FILESYSTEM_OK;
}


gs_filesystem_status_t gs_filesystem_prepare_pivot_root(
    const gs_filesystem_root_t *root)
{
    if (root == NULL || !root->active || root->root_fd < 0)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (mkdirat(root->root_fd, GS_FILESYSTEM_OLD_ROOT_DIRECTORY, 0700) != 0)
        return errno == EEXIST ? GS_FILESYSTEM_ERROR_UNSAFE_PATH
                               : GS_FILESYSTEM_ERROR_SYSTEM;
    return GS_FILESYSTEM_OK;
}

gs_filesystem_status_t gs_filesystem_pivot_root(
    const gs_filesystem_root_t *root,
    const gs_filesystem_config_t *config)
{
    struct stat pinned_stat, path_stat;
    int path_fd;

    if (root == NULL || !root->active || root->root_fd < 0 ||
        gs_filesystem_config_validate(config) != GS_FILESYSTEM_OK)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;

    /* Ensure the configured path still identifies the pinned root handle. */
    path_fd = open_absolute_directory(config->rootfs_path);
    if (path_fd < 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (fstat(root->root_fd, &pinned_stat) != 0 ||
        fstat(path_fd, &path_stat) != 0) {
        (void)close(path_fd);
        return GS_FILESYSTEM_ERROR_SYSTEM;
    }
    (void)close(path_fd);
    if (pinned_stat.st_dev != path_stat.st_dev ||
        pinned_stat.st_ino != path_stat.st_ino)
        return GS_FILESYSTEM_ERROR_UNSAFE_PATH;

    /* The session root and its ancestors must not be concurrently renamed. */
    if (mount(config->rootfs_path, config->rootfs_path, NULL,
              MS_BIND | MS_REC, NULL) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (chdir(config->rootfs_path) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (syscall(SYS_pivot_root, ".", GS_FILESYSTEM_OLD_ROOT_DIRECTORY) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (chdir("/") != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (umount2("/" GS_FILESYSTEM_OLD_ROOT_DIRECTORY, MNT_DETACH) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (rmdir("/" GS_FILESYSTEM_OLD_ROOT_DIRECTORY) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    return GS_FILESYSTEM_OK;
}

gs_filesystem_status_t gs_filesystem_cleanup_pivot_root(
    const gs_filesystem_root_t *root)
{
    if (root == NULL || !root->active || root->root_fd < 0)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (unlinkat(root->root_fd, GS_FILESYSTEM_OLD_ROOT_DIRECTORY,
                 AT_REMOVEDIR) == 0 || errno == ENOENT)
        return GS_FILESYSTEM_OK;
    return GS_FILESYSTEM_ERROR_SYSTEM;
}

gs_filesystem_status_t gs_filesystem_mount_proc(void)
{
    struct stat proc_stat;

    if (stat("/proc", &proc_stat) != 0 || !S_ISDIR(proc_stat.st_mode))
        return GS_FILESYSTEM_ERROR_SYSTEM;
    if (mount("proc", "/proc", "proc",
              MS_NOSUID | MS_NODEV | MS_NOEXEC, NULL) != 0)
        return GS_FILESYSTEM_ERROR_SYSTEM;
    return GS_FILESYSTEM_OK;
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

static int descriptor_path(int fd, char *buffer, size_t capacity)
{
    int length = snprintf(buffer, capacity, "/proc/self/fd/%d", fd);
    return length > 0 && (size_t)length < capacity;
}

static gs_filesystem_status_t unmount_state_internal(
    gs_filesystem_mount_state_t *state)
{
    gs_filesystem_status_t status = GS_FILESYSTEM_OK;

    while (state->mounted_count > 0) {
        size_t index = state->mounted_count - 1;
        int fd = state->target_fds[index];
        char target[64];

        if (fd >= 0 && descriptor_path(fd, target, sizeof(target)) &&
            umount2(target, MNT_DETACH) != 0)
            status = GS_FILESYSTEM_ERROR_SYSTEM;
        if (fd >= 0) (void)close(fd);
        state->target_fds[index] = -1;
        state->mounted_count--;
    }

    state->active = 0;
    return status;
}

gs_filesystem_status_t gs_filesystem_unmount_all(
    gs_filesystem_mount_state_t *state)
{
    if (state == NULL || !state->active ||
        state->mounted_count > GS_FILESYSTEM_MAX_MOUNTS)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    return unmount_state_internal(state);
}

gs_filesystem_status_t gs_filesystem_apply_mounts(
    const gs_filesystem_root_t *root,
    const gs_filesystem_config_t *config,
    gs_filesystem_mount_state_t *state)
{
    size_t i;

    if (root == NULL || !root->active || root->root_fd < 0 ||
        state == NULL || config == NULL)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (state->active || state->mounted_count != 0)
        return GS_FILESYSTEM_ERROR_INVALID_ARGUMENT;
    if (gs_filesystem_config_validate(config) != GS_FILESYSTEM_OK)
        return gs_filesystem_config_validate(config);
    if (config->mount_count == 0) {
        state->active = 1;
        return GS_FILESYSTEM_OK;
    }

    state->active = 1;
    for (i = 0; i < config->mount_count; ++i) {
        const gs_filesystem_mount_t *mount_plan = &config->mounts[i];
        int target_fd = -1;
        int source_fd = -1;
        char target_path[64];
        char source_path[64];
        int mount_result = -1;
        int bind_mounted = 0;

        if (gs_filesystem_root_open_directory(
                root, mount_plan->destination, 1, 0700, &target_fd) !=
            GS_FILESYSTEM_OK)
            goto rollback;

        if (!descriptor_path(target_fd, target_path, sizeof(target_path))) {
            (void)close(target_fd);
            goto rollback;
        }

        if (mount_plan->type == GS_FILESYSTEM_MOUNT_BIND) {
            if (gs_filesystem_open_bind_source(mount_plan->source,
                                               &source_fd) !=
                GS_FILESYSTEM_OK) {
                (void)close(target_fd);
                goto rollback;
            }
            if (!descriptor_path(source_fd, source_path,
                                 sizeof(source_path))) {
                (void)close(source_fd);
                (void)close(target_fd);
                goto rollback;
            }

            mount_result = mount(source_path, target_path, NULL, MS_BIND, NULL);
            (void)close(source_fd);
            if (mount_result == 0) {
                bind_mounted = 1;
                unsigned long remount_flags =
                    MS_BIND | MS_REMOUNT | MS_NOSUID | MS_NODEV | MS_NOEXEC;
                if ((mount_plan->flags & GS_FILESYSTEM_MOUNT_READ_WRITE) == 0)
                    remount_flags |= MS_RDONLY;
                mount_result = mount(NULL, target_path, NULL,
                                     remount_flags, NULL);
            }
        } else if (mount_plan->type == GS_FILESYSTEM_MOUNT_TMPFS) {
            char options[96];
            int length = snprintf(options, sizeof(options),
                                  "size=%" PRIu64 ",mode=0700",
                                  mount_plan->size_limit_bytes);
            if (length > 0 && (size_t)length < sizeof(options))
                mount_result = mount("tmpfs", target_path, "tmpfs",
                                     MS_NOSUID | MS_NODEV | MS_NOEXEC,
                                     options);
        }

        if (mount_result != 0) {
            /* If bind succeeded but its security remount failed, undo it. */
            if (bind_mounted)
                (void)umount2(target_path, MNT_DETACH);
            (void)close(target_fd);
            goto rollback;
        }

        state->target_fds[state->mounted_count++] = target_fd;
    }

    return GS_FILESYSTEM_OK;

rollback:
    (void)unmount_state_internal(state);
    return GS_FILESYSTEM_ERROR_SYSTEM;
}

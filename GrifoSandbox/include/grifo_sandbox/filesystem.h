#ifndef GRIFO_SANDBOX_FILESYSTEM_H
#define GRIFO_SANDBOX_FILESYSTEM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define GS_FILESYSTEM_MAX_PATH_LENGTH 4095u
#define GS_FILESYSTEM_MAX_MOUNTS 64u
#define GS_FILESYSTEM_OLD_ROOT_DIRECTORY ".grifo-oldroot"

typedef enum gs_filesystem_status {
    GS_FILESYSTEM_OK = 0,
    GS_FILESYSTEM_ERROR_INVALID_ARGUMENT,
    GS_FILESYSTEM_ERROR_UNSAFE_PATH,
    GS_FILESYSTEM_ERROR_DUPLICATE_DESTINATION,
    GS_FILESYSTEM_ERROR_UNSUPPORTED_MOUNT,
    GS_FILESYSTEM_ERROR_LIMIT_EXCEEDED,
    GS_FILESYSTEM_ERROR_SYSTEM
} gs_filesystem_status_t;

typedef enum gs_filesystem_mount_type {
    GS_FILESYSTEM_MOUNT_BIND = 1,
    GS_FILESYSTEM_MOUNT_TMPFS = 2
} gs_filesystem_mount_type_t;

/* Bind mounts are read-only unless READ_WRITE is explicitly requested. */
#define GS_FILESYSTEM_MOUNT_READ_WRITE (1u << 0)
#define GS_FILESYSTEM_MOUNT_SUPPORTED_FLAGS GS_FILESYSTEM_MOUNT_READ_WRITE

typedef struct gs_filesystem_mount {
    gs_filesystem_mount_type_t type;
    /* Required absolute host path for BIND; must be NULL for TMPFS. */
    const char *source;
    /* Required relative path inside the session rootfs. */
    const char *destination;
    /* Required nonzero byte limit for TMPFS; must be zero for BIND. */
    uint64_t size_limit_bytes;
    /* Only GS_FILESYSTEM_MOUNT_READ_WRITE is currently supported. */
    uint32_t flags;
} gs_filesystem_mount_t;

typedef struct gs_filesystem_config {
    /* Absolute, pre-created, session-specific rootfs directory. */
    const char *rootfs_path;
    /* Relative path inside rootfs; NULL or empty selects the root. */
    const char *working_directory;
    const gs_filesystem_mount_t *mounts;
    size_t mount_count;
    /* Mount a private procfs at /proc after entering the PID namespace. */
    int mount_proc;
} gs_filesystem_config_t;

/* Open directory handle pinned to a validated rootfs path. */
typedef struct gs_filesystem_root {
    int root_fd;
    int active;
} gs_filesystem_root_t;

#define GS_FILESYSTEM_CONFIG_INIT { NULL, NULL, NULL, 0, 0 }
#define GS_FILESYSTEM_ROOT_INIT { -1, 0 }

/*
 * Validate the declarative filesystem plan without touching the filesystem.
 * This does not resolve symlinks, create directories, mount filesystems,
 * pivot_root, or provide filesystem isolation.
 */
gs_filesystem_status_t gs_filesystem_config_validate(
    const gs_filesystem_config_t *config);

/*
 * Open an existing directory by walking every absolute path component from
 * "/" with openat() and O_NOFOLLOW. The caller must initialize root with
 * GS_FILESYSTEM_ROOT_INIT and close it with gs_filesystem_root_close().
 */
gs_filesystem_status_t gs_filesystem_root_open(
    const char *rootfs_path, gs_filesystem_root_t *root);

/*
 * Open a directory beneath root using descriptor-relative traversal.
 * relative_path must be non-empty and contain no ".", "..", or empty
 * components. When create_missing is nonzero, missing components are
 * created with mode (subject to umask); existing components are never
 * followed if they are symlinks. The returned descriptor is owned by caller.
 */
gs_filesystem_status_t gs_filesystem_root_open_directory(
    const gs_filesystem_root_t *root, const char *relative_path,
    int create_missing, unsigned int mode, int *directory_fd);

/*
 * Open an existing absolute directory intended as a bind-mount source.
 * Symlinks in every path component are rejected. The returned descriptor is
 * owned by caller. This API currently accepts directories only.
 */
gs_filesystem_status_t gs_filesystem_open_bind_source(
    const char *source_path, int *source_fd);

/*
 * Mount transaction state. Initialize with GS_FILESYSTEM_MOUNT_STATE_INIT.
 * Successful mounts remain active until gs_filesystem_unmount_all().
 */
typedef struct gs_filesystem_mount_state {
    int target_fds[GS_FILESYSTEM_MAX_MOUNTS];
    size_t mounted_count;
    int active;
} gs_filesystem_mount_state_t;

#define GS_FILESYSTEM_MOUNT_STATE_INIT { { -1 }, 0, 0 }

/*
 * Apply bind and tmpfs mounts inside an already-created, private mount
 * namespace. Requires a usable /proc/self/fd. The root handle pins the
 * destination tree. On failure, mounts made by this call are rolled back.
 * This function does not create a mount namespace or pivot_root.
 */
gs_filesystem_status_t gs_filesystem_apply_mounts(
    const gs_filesystem_root_t *root,
    const gs_filesystem_config_t *config,
    gs_filesystem_mount_state_t *state);

/* Unmount in reverse order and close retained destination descriptors. */
gs_filesystem_status_t gs_filesystem_unmount_all(
    gs_filesystem_mount_state_t *state);

/*
 * Reserve the private put_old directory before fork. Fails if the reserved
 * name already exists. The parent must call cleanup after the child exits.
 */
gs_filesystem_status_t gs_filesystem_prepare_pivot_root(
    const gs_filesystem_root_t *root);

/*
 * In the child, bind rootfs recursively onto itself and pivot_root into it.
 * Requires a private mount namespace and a successful prepare call. The
 * configured rootfs path and its ancestors must not be renamed concurrently.
 */
gs_filesystem_status_t gs_filesystem_pivot_root(
    const gs_filesystem_root_t *root,
    const gs_filesystem_config_t *config);

/* Remove the reserved directory if it remains after child termination. */
gs_filesystem_status_t gs_filesystem_cleanup_pivot_root(
    const gs_filesystem_root_t *root);

/*
 * Mount procfs at /proc. Call only from the first process (PID 1) inside
 * the target PID namespace, after pivot_root and after preparing /proc.
 */
gs_filesystem_status_t gs_filesystem_mount_proc(void);

/* Close a root handle and reset it to GS_FILESYSTEM_ROOT_INIT. */
void gs_filesystem_root_close(gs_filesystem_root_t *root);

const char *gs_filesystem_status_string(gs_filesystem_status_t status);

#ifdef __cplusplus
}
#endif
#endif

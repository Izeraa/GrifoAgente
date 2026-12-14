#define _GNU_SOURCE
#include "grifo_sandbox/process.h"
#include "grifo_sandbox/filesystem.h"
#include "grifo_sandbox/fd_manager.h"
#include "grifo_sandbox/security.h"
#include "grifo_sandbox/pid_manager.h"

#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

typedef struct gs_buffer {
    char *data;
    size_t size;
} gs_buffer_t;

static int buffer_append_limited(gs_buffer_t *buffer, const char *data,
                                 size_t size, size_t limit, int *truncated)
{
    size_t accepted = size;
    char *next;
    if (limit != 0) {
        size_t remaining = buffer->size < limit ? limit - buffer->size : 0;
        if (accepted > remaining) {
            accepted = remaining;
            *truncated = 1;
        }
    }
    if (accepted == 0) return 1;
    if (accepted > (size_t)-1 - buffer->size - 1) return 0;
    next = realloc(buffer->data, buffer->size + accepted + 1);
    if (next == NULL) return 0;
    buffer->data = next;
    memcpy(buffer->data + buffer->size, data, accepted);
    buffer->size += accepted;
    buffer->data[buffer->size] = '\0';
    return 1;
}

static void close_fd(int *fd)
{
    if (*fd >= 0) {
        (void)close(*fd);
        *fd = -1;
    }
}

static int valid_spec(const gs_process_spec_t *spec)
{
    return spec != NULL && spec->argv != NULL &&
           spec->argv[0] != NULL && spec->argv[0][0] != '\0';
}

static long long monotonic_ms(void)
{
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) return -1;
    return (long long)now.tv_sec * 1000LL + now.tv_nsec / 1000000LL;
}

static int remaining_timeout(const gs_process_spec_t *spec, long long deadline)
{
    long long now, remaining;
    if (spec->timeout_ms == 0) return -1;
    now = monotonic_ms();
    if (now < 0) return 0;
    remaining = deadline - now;
    if (remaining <= 0) return 0;
    return remaining > 2147483647LL ? 2147483647 : (int)remaining;
}

static void kill_process_group(pid_t pid, gs_resource_group_t *group)
{
    /* cgroup.kill also catches descendants that escaped with setsid().
       Keep the process-group fallback for kernels without cgroup.kill. */
    if (group != NULL &&
        gs_resource_group_kill(group) == GS_RESOURCE_OK)
        return;
    if (kill(-pid, SIGKILL) != 0 && errno != ESRCH)
        (void)kill(pid, SIGKILL);
}

static void reap_child(pid_t pid)
{
    int status;
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR) { }
}

void gs_process_result_free(gs_process_result_t *result)
{
    if (result == NULL) return;
    free(result->stdout_data);
    free(result->stderr_data);
    memset(result, 0, sizeof(*result));
}

static gs_process_status_t process_run_internal(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_filesystem_config_t *filesystem,
    const gs_filesystem_root_t *filesystem_root,
    const gs_security_config_t *security,
    gs_process_result_t *result)
{
    int out_pipe[2] = {-1, -1}, err_pipe[2] = {-1, -1};
    int gate_pipe[2] = {-1, -1};
    int user_pipe[2] = {-1, -1};
    int needs_gate = group != NULL;
    int needs_user_gate = user_namespace != NULL;
    pid_t pid;
    int child_status = 0, out_open = 1, err_open = 1;
    int failed = 0, timed_out = 0, truncated = 0, child_reaped = 0;
    long long deadline = 0;
    gs_buffer_t out = {NULL, 0}, err = {NULL, 0};
    char chunk[4096];

    if (!valid_spec(spec) || result == NULL ||
        (group != NULL && (!group->active || group->group_fd < 0)) ||
        (namespaces != NULL &&
         gs_namespace_config_validate(namespaces) != GS_NAMESPACE_OK) ||
        (user_namespace != NULL &&
         gs_user_namespace_config_validate(user_namespace) != GS_USER_NAMESPACE_OK) ||
        (security != NULL && gs_security_config_validate(security) != GS_SECURITY_OK) ||
        (filesystem != NULL &&
         (filesystem_root == NULL || !filesystem_root->active ||
          filesystem_root->root_fd < 0 ||
          gs_filesystem_config_validate(filesystem) != GS_FILESYSTEM_OK ||
          namespaces == NULL ||
          (namespaces->flags & GS_NAMESPACE_MOUNT) == 0 ||
          spec->working_directory != NULL)))
        return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    memset(result, 0, sizeof(*result));
    result->exit_code = -1;

    if (spec->timeout_ms != 0) {
        long long now = monotonic_ms();
        if (now < 0) return GS_PROCESS_ERROR_SYSTEM;
        deadline = now + (long long)spec->timeout_ms;
    }

    if (pipe(out_pipe) != 0 || pipe(err_pipe) != 0 ||
        (needs_gate && socketpair(AF_UNIX, SOCK_STREAM, 0, gate_pipe) != 0) ||
        (needs_user_gate && socketpair(AF_UNIX, SOCK_STREAM, 0, user_pipe) != 0)) {
        close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
        close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
        close_fd(&gate_pipe[0]); close_fd(&gate_pipe[1]);
        close_fd(&user_pipe[0]); close_fd(&user_pipe[1]);
        return GS_PROCESS_ERROR_SYSTEM;
    }

    pid = fork();
    if (pid < 0) {
        close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
        close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
        close_fd(&gate_pipe[0]); close_fd(&gate_pipe[1]);
        close_fd(&user_pipe[0]); close_fd(&user_pipe[1]);
        return GS_PROCESS_ERROR_SYSTEM;
    }

    if (pid == 0) {
        close(out_pipe[0]);
        close(err_pipe[0]);
        if (needs_user_gate) close(user_pipe[0]);
        (void)setpgid(0, 0);
        if (needs_gate) {
            char release;
            ssize_t amount;
            close(gate_pipe[0]);
            do {
                amount = read(gate_pipe[1], &release, 1);
            } while (amount < 0 && errno == EINTR);
            close(gate_pipe[1]);
            if (amount != 1 || release != 'G') _exit(125);
        }
        if (needs_user_gate) {
            char ready = 'U', release;
            ssize_t amount;
            if (gs_user_namespace_enter() != GS_USER_NAMESPACE_OK)
                _exit(125);
            do {
                amount = send(user_pipe[1], &ready, 1, MSG_NOSIGNAL);
            } while (amount < 0 && errno == EINTR);
            if (amount != 1) _exit(125);
            do {
                amount = read(user_pipe[1], &release, 1);
            } while (amount < 0 && errno == EINTR);
            close(user_pipe[1]);
            if (amount != 1 || release != 'G') _exit(125);
        }
        if (namespaces != NULL &&
            gs_namespace_enter(namespaces) != GS_NAMESPACE_OK)
            _exit(125);
        if (filesystem != NULL) {
            gs_filesystem_mount_state_t mount_state =
                GS_FILESYSTEM_MOUNT_STATE_INIT;
            if (gs_filesystem_apply_mounts(filesystem_root, filesystem,
                                           &mount_state) != GS_FILESYSTEM_OK)
                _exit(126);
            if (gs_filesystem_pivot_root(filesystem_root, filesystem) !=
                GS_FILESYSTEM_OK)
                _exit(126);
            if (filesystem->working_directory != NULL &&
                filesystem->working_directory[0] != '\0' &&
                chdir(filesystem->working_directory) != 0)
                _exit(126);
        }
        if (dup2(out_pipe[1], STDOUT_FILENO) < 0 ||
            dup2(err_pipe[1], STDERR_FILENO) < 0)
            _exit(126);
        close(out_pipe[1]);
        close(err_pipe[1]);
        if (spec->working_directory != NULL &&
            chdir(spec->working_directory) != 0)
            _exit(126);
        if (security != NULL && gs_security_apply(security) != GS_SECURITY_OK)
            _exit(126);
        /*
         * All handshakes and capture-pipe setup are complete. Keep only
         * stdin/stdout/stderr so host descriptors cannot cross exec.
         */
        if (gs_fd_close_from(STDERR_FILENO + 1) != GS_FD_OK)
            _exit(126);

        if (namespaces != NULL &&
            (namespaces->flags & GS_NAMESPACE_PID) != 0) {
            pid_t init_pid;
            int init_status = 0;
            gs_pid_config_t pid_config = GS_PID_CONFIG_INIT;
            gs_pid_result_t pid_result;

            /*
             * gs_namespace_enter() prepared CLONE_NEWPID above. The next
             * child is PID 1; the launcher remains outside the new PID ns
             * and waits for the init/reaper to report the workload result.
             */
            init_pid = fork();
            if (init_pid < 0) _exit(126);
            if (init_pid == 0) {
                if (filesystem != NULL && filesystem->mount_proc &&
                    gs_filesystem_mount_proc() != GS_FILESYSTEM_OK)
                    _exit((errno == EPERM || errno == EACCES) ? 125 : 126);
                gs_pid_status_t pid_status =
                    gs_pid_manager_supervise(spec->argv, &pid_config,
                                             &pid_result);
                if (pid_status != GS_PID_OK) _exit(126);
                _exit(pid_result.exit_code < 0 ? 126 : pid_result.exit_code);
            }

            while (waitpid(init_pid, &init_status, 0) < 0) {
                if (errno == EINTR) continue;
                (void)kill(init_pid, SIGKILL);
                _exit(126);
            }
            if (WIFEXITED(init_status)) _exit(WEXITSTATUS(init_status));
            if (WIFSIGNALED(init_status)) _exit(128 + WTERMSIG(init_status));
            _exit(126);
        }

        execvp(spec->argv[0], (char *const *)spec->argv);
        _exit(errno == ENOENT ? 127 : 126);
    }

    (void)setpgid(pid, pid);
    if (needs_user_gate) close_fd(&user_pipe[1]);
    if (needs_gate) {
        char release = 'G';
        ssize_t amount;
        gs_resource_status_t attach_status;
        close_fd(&gate_pipe[1]);
        attach_status = gs_resource_group_attach(group, pid);
        if (attach_status != GS_RESOURCE_OK) {
            close_fd(&gate_pipe[0]);
            close_fd(&user_pipe[0]);
            close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
            close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
            reap_child(pid);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        do {
            amount = send(gate_pipe[0], &release, 1, MSG_NOSIGNAL);
        } while (amount < 0 && errno == EINTR);
        close_fd(&gate_pipe[0]);
        if (amount != 1) {
            kill_process_group(pid, group);
            close_fd(&user_pipe[0]);
            close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
            close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
            reap_child(pid);
            return GS_PROCESS_ERROR_SYSTEM;
        }
    }

    if (needs_user_gate) {
        char ready;
        char release = 'G';
        ssize_t amount;
        do {
            amount = recv(user_pipe[0], &ready, 1, 0);
        } while (amount < 0 && errno == EINTR);
        if (amount != 1 || ready != 'U' ||
            gs_user_namespace_map_process(pid, user_namespace) !=
                GS_USER_NAMESPACE_OK) {
            kill_process_group(pid, group);
            close_fd(&user_pipe[0]);
            close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
            close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
            reap_child(pid);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        do {
            amount = send(user_pipe[0], &release, 1, MSG_NOSIGNAL);
        } while (amount < 0 && errno == EINTR);
        close_fd(&user_pipe[0]);
        if (amount != 1) {
            kill_process_group(pid, group);
            close_fd(&out_pipe[0]); close_fd(&out_pipe[1]);
            close_fd(&err_pipe[0]); close_fd(&err_pipe[1]);
            reap_child(pid);
            return GS_PROCESS_ERROR_SYSTEM;
        }
    }

    close_fd(&out_pipe[1]);
    close_fd(&err_pipe[1]);

    while (out_open || err_open || !child_reaped) {
        struct pollfd fds[2];
        nfds_t count = 0;
        int out_index = -1, err_index = -1, poll_result, wait_ms;

        if (!timed_out && spec->timeout_ms != 0) {
            wait_ms = remaining_timeout(spec, deadline);
            if (wait_ms == 0) {
                timed_out = 1;
                kill_process_group(pid, group);
            }
        } else {
            wait_ms = (!out_open && !err_open) ? 20 : -1;
        }
        if (out_open) {
            out_index = (int)count;
            fds[count].fd = out_pipe[0];
            fds[count].events = POLLIN | POLLHUP;
            fds[count++].revents = 0;
        }
        if (err_open) {
            err_index = (int)count;
            fds[count].fd = err_pipe[0];
            fds[count].events = POLLIN | POLLHUP;
            fds[count++].revents = 0;
        }
        do {
            poll_result = poll(fds, count, wait_ms);
        } while (poll_result < 0 && errno == EINTR);
        if (poll_result < 0) {
            failed = 1;
            kill_process_group(pid, group);
            break;
        }
        if (!child_reaped) {
            pid_t waited = waitpid(pid, &child_status, WNOHANG);
            if (waited == pid) child_reaped = 1;
            else if (waited < 0 && errno != EINTR) {
                failed = 1;
                kill_process_group(pid, group);
                break;
            }
        }
        if (poll_result == 0) {
            if (!timed_out && spec->timeout_ms != 0 &&
                remaining_timeout(spec, deadline) == 0) {
                timed_out = 1;
                kill_process_group(pid, group);
            }
            continue;
        }
        if (out_index >= 0 &&
            (fds[out_index].revents & (POLLIN | POLLHUP | POLLERR))) {
            ssize_t amount = read(out_pipe[0], chunk, sizeof(chunk));
            if (amount > 0) {
                if (!buffer_append_limited(&out, chunk, (size_t)amount,
                                           spec->max_output_bytes, &truncated)) {
                    failed = 2;
                    kill_process_group(pid, group);
                    break;
                }
            } else if (amount == 0 || (amount < 0 && errno != EINTR)) {
                close_fd(&out_pipe[0]);
                out_open = 0;
            }
        }
        if (err_index >= 0 &&
            (fds[err_index].revents & (POLLIN | POLLHUP | POLLERR))) {
            ssize_t amount = read(err_pipe[0], chunk, sizeof(chunk));
            if (amount > 0) {
                if (!buffer_append_limited(&err, chunk, (size_t)amount,
                                           spec->max_output_bytes, &truncated)) {
                    failed = 2;
                    kill_process_group(pid, group);
                    break;
                }
            } else if (amount == 0 || (amount < 0 && errno != EINTR)) {
                close_fd(&err_pipe[0]);
                err_open = 0;
            }
        }
    }

    close_fd(&out_pipe[0]);
    close_fd(&err_pipe[0]);
    if (failed) kill_process_group(pid, group);
    while (!child_reaped && waitpid(pid, &child_status, 0) < 0) {
        if (errno != EINTR) {
            free(out.data);
            free(err.data);
            return GS_PROCESS_ERROR_SYSTEM;
        }
    }
    if (failed) {
        free(out.data);
        free(err.data);
        return failed == 2 ? GS_PROCESS_ERROR_NO_MEMORY : GS_PROCESS_ERROR_SYSTEM;
    }
    if (out.data == NULL) out.data = calloc(1, 1);
    if (err.data == NULL) err.data = calloc(1, 1);
    if (out.data == NULL || err.data == NULL) {
        free(out.data);
        free(err.data);
        return GS_PROCESS_ERROR_NO_MEMORY;
    }
    result->stdout_data = out.data;
    result->stdout_size = out.size;
    result->stderr_data = err.data;
    result->stderr_size = err.size;
    result->timed_out = timed_out;
    result->output_truncated = truncated;
    if (WIFEXITED(child_status))
        result->exit_code = WEXITSTATUS(child_status);
    else if (WIFSIGNALED(child_status)) {
        result->term_signal = WTERMSIG(child_status);
        result->exit_code = 128 + result->term_signal;
    }
    return GS_PROCESS_OK;
}

gs_process_status_t gs_process_run(const gs_process_spec_t *spec,
                                   gs_process_result_t *result)
{
    return process_run_internal(spec, NULL, NULL, NULL, NULL, NULL, NULL, result);
}

gs_process_status_t gs_process_run_in_group(const gs_process_spec_t *spec,
                                            gs_resource_group_t *group,
                                            gs_process_result_t *result)
{
    if (group == NULL) return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    return process_run_internal(spec, group, NULL, NULL, NULL, NULL, NULL, result);
}

gs_process_status_t gs_process_run_with_namespaces(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces, gs_process_result_t *result)
{
    if (namespaces == NULL) return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    return process_run_internal(spec, group, namespaces, NULL, NULL, NULL, NULL, result);
}

gs_process_status_t gs_process_run_with_user_namespace(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    gs_process_result_t *result)
{
    if (user_namespace == NULL) return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    return process_run_internal(spec, group, namespaces, user_namespace, NULL, NULL, NULL, result);
}


gs_process_status_t gs_process_run_with_filesystem(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_filesystem_config_t *filesystem,
    gs_process_result_t *result)
{
    gs_filesystem_root_t root = GS_FILESYSTEM_ROOT_INIT;
    gs_process_status_t status;
    size_t i;

    if (!valid_spec(spec) || filesystem == NULL || result == NULL ||
        namespaces == NULL ||
        (namespaces->flags & GS_NAMESPACE_MOUNT) == 0 ||
        (filesystem->mount_proc &&
         (namespaces->flags & GS_NAMESPACE_PID) == 0) ||
        spec->working_directory != NULL ||
        gs_filesystem_config_validate(filesystem) != GS_FILESYSTEM_OK ||
        (user_namespace != NULL &&
         gs_user_namespace_config_validate(user_namespace) != GS_USER_NAMESPACE_OK) ||
        (group != NULL && (!group->active || group->group_fd < 0)))
        return GS_PROCESS_ERROR_INVALID_ARGUMENT;

    if (gs_filesystem_root_open(filesystem->rootfs_path, &root) !=
        GS_FILESYSTEM_OK)
        return GS_PROCESS_ERROR_SYSTEM;

    /* Prepare mountpoints and cwd while still in the host context. */
    if (filesystem->mount_proc) {
        int fd = -1;
        if (gs_filesystem_root_open_directory(&root, "proc", 1, 0555, &fd) !=
            GS_FILESYSTEM_OK) {
            gs_filesystem_root_close(&root);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        (void)close(fd);
    }
    if (filesystem->working_directory != NULL &&
        filesystem->working_directory[0] != '\0') {
        int fd = -1;
        if (gs_filesystem_root_open_directory(&root,
                filesystem->working_directory, 1, 0700, &fd) != GS_FILESYSTEM_OK) {
            gs_filesystem_root_close(&root);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        (void)close(fd);
    }
    for (i = 0; i < filesystem->mount_count; ++i) {
        int fd = -1;
        if (gs_filesystem_root_open_directory(&root,
                filesystem->mounts[i].destination, 1, 0700, &fd) != GS_FILESYSTEM_OK) {
            gs_filesystem_root_close(&root);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        (void)close(fd);
    }

    if (gs_filesystem_prepare_pivot_root(&root) != GS_FILESYSTEM_OK) {
        gs_filesystem_root_close(&root);
        return GS_PROCESS_ERROR_SYSTEM;
    }

    status = process_run_internal(spec, group, namespaces, user_namespace,
                                  filesystem, &root, NULL, result);
    if (gs_filesystem_cleanup_pivot_root(&root) != GS_FILESYSTEM_OK)
        status = GS_PROCESS_ERROR_SYSTEM;
    gs_filesystem_root_close(&root);
    return status;
}

const char *gs_process_status_string(gs_process_status_t status)
{
    switch (status) {
    case GS_PROCESS_OK: return "success";
    case GS_PROCESS_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_PROCESS_ERROR_SYSTEM: return "system call failed";
    case GS_PROCESS_ERROR_NO_MEMORY: return "out of memory";
    default: return "unknown process status";
    }
}

gs_process_status_t gs_process_run_with_security(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_security_config_t *security, gs_process_result_t *result)
{
    if (security == NULL) return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    return process_run_internal(spec, group, namespaces, user_namespace,
                                NULL, NULL, security, result);
}

gs_process_status_t gs_process_run_with_filesystem_security(
    const gs_process_spec_t *spec, gs_resource_group_t *group,
    const gs_namespace_config_t *namespaces,
    const gs_user_namespace_config_t *user_namespace,
    const gs_filesystem_config_t *filesystem,
    const gs_security_config_t *security, gs_process_result_t *result)
{
    gs_filesystem_root_t root = GS_FILESYSTEM_ROOT_INIT;
    gs_process_status_t status;
    size_t i;

    if (!valid_spec(spec) || filesystem == NULL || security == NULL ||
        result == NULL || namespaces == NULL ||
        (namespaces->flags & GS_NAMESPACE_MOUNT) == 0 ||
        spec->working_directory != NULL ||
        gs_filesystem_config_validate(filesystem) != GS_FILESYSTEM_OK ||
        gs_security_config_validate(security) != GS_SECURITY_OK ||
        (user_namespace != NULL &&
         gs_user_namespace_config_validate(user_namespace) != GS_USER_NAMESPACE_OK) ||
        (group != NULL && (!group->active || group->group_fd < 0)))
        return GS_PROCESS_ERROR_INVALID_ARGUMENT;

    if (gs_filesystem_root_open(filesystem->rootfs_path, &root) != GS_FILESYSTEM_OK)
        return GS_PROCESS_ERROR_SYSTEM;

    if (filesystem->working_directory != NULL &&
        filesystem->working_directory[0] != '\0') {
        int fd = -1;
        if (gs_filesystem_root_open_directory(&root, filesystem->working_directory,
                1, 0700, &fd) != GS_FILESYSTEM_OK) {
            gs_filesystem_root_close(&root);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        (void)close(fd);
    }
    for (i = 0; i < filesystem->mount_count; ++i) {
        int fd = -1;
        if (gs_filesystem_root_open_directory(&root,
                filesystem->mounts[i].destination, 1, 0700, &fd) != GS_FILESYSTEM_OK) {
            gs_filesystem_root_close(&root);
            return GS_PROCESS_ERROR_SYSTEM;
        }
        (void)close(fd);
    }
    if (gs_filesystem_prepare_pivot_root(&root) != GS_FILESYSTEM_OK) {
        gs_filesystem_root_close(&root);
        return GS_PROCESS_ERROR_SYSTEM;
    }

    status = process_run_internal(spec, group, namespaces, user_namespace,
                                  filesystem, &root, security, result);
    if (gs_filesystem_cleanup_pivot_root(&root) != GS_FILESYSTEM_OK)
        status = GS_PROCESS_ERROR_SYSTEM;
    gs_filesystem_root_close(&root);
    return status;
}

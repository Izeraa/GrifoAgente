#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/process.h"
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

typedef struct gs_buffer { char *data; size_t size; } gs_buffer_t;

static int buffer_append(gs_buffer_t *b, const char *data, size_t size)
{
    char *next;
    if (size > (size_t)-1 - b->size - 1) return 0;
    next = realloc(b->data, b->size + size + 1);
    if (next == NULL) return 0;
    b->data = next;
    memcpy(b->data + b->size, data, size);
    b->size += size;
    b->data[b->size] = '\0';
    return 1;
}
static void close_fd(int *fd) { if (*fd >= 0) { (void)close(*fd); *fd = -1; } }
static int valid_spec(const gs_process_spec_t *s)
{
    return s != NULL && s->argv != NULL && s->argv[0] != NULL && s->argv[0][0] != '\0';
}
void gs_process_result_free(gs_process_result_t *r)
{
    if (r == NULL) return;
    free(r->stdout_data); free(r->stderr_data);
    memset(r, 0, sizeof(*r));
}
gs_process_status_t gs_process_run(const gs_process_spec_t *spec, gs_process_result_t *result)
{
    int op[2] = {-1, -1}, ep[2] = {-1, -1};
    pid_t pid;
    int status = 0, out_open = 1, err_open = 1, failed = 0;
    gs_buffer_t out = {NULL, 0}, err = {NULL, 0};
    char chunk[4096];

    if (!valid_spec(spec) || result == NULL) return GS_PROCESS_ERROR_INVALID_ARGUMENT;
    memset(result, 0, sizeof(*result));
    result->exit_code = -1;
    if (pipe(op) != 0 || pipe(ep) != 0) {
        close_fd(&op[0]); close_fd(&op[1]); close_fd(&ep[0]); close_fd(&ep[1]);
        return GS_PROCESS_ERROR_SYSTEM;
    }
    pid = fork();
    if (pid < 0) {
        close_fd(&op[0]); close_fd(&op[1]); close_fd(&ep[0]); close_fd(&ep[1]);
        return GS_PROCESS_ERROR_SYSTEM;
    }
    if (pid == 0) {
        close(op[0]); close(ep[0]);
        if (dup2(op[1], STDOUT_FILENO) < 0 || dup2(ep[1], STDERR_FILENO) < 0) _exit(126);
        close(op[1]); close(ep[1]);
        if (spec->working_directory != NULL && chdir(spec->working_directory) != 0) _exit(126);
        execvp(spec->argv[0], (char *const *)spec->argv);
        _exit(errno == ENOENT ? 127 : 126);
    }
    close_fd(&op[1]); close_fd(&ep[1]);

    while (out_open || err_open) {
        struct pollfd fds[2];
        nfds_t count = 0;
        int oi = -1, ei = -1, pr;
        if (out_open) { oi = (int)count; fds[count].fd = op[0]; fds[count].events = POLLIN | POLLHUP; fds[count++].revents = 0; }
        if (err_open) { ei = (int)count; fds[count].fd = ep[0]; fds[count].events = POLLIN | POLLHUP; fds[count++].revents = 0; }
        do { pr = poll(fds, count, -1); } while (pr < 0 && errno == EINTR);
        if (pr < 0) { failed = 1; break; }
        if (oi >= 0 && (fds[oi].revents & (POLLIN | POLLHUP | POLLERR))) {
            ssize_t n = read(op[0], chunk, sizeof(chunk));
            if (n > 0) { if (!buffer_append(&out, chunk, (size_t)n)) { failed = 2; break; } }
            else if (n == 0 || (n < 0 && errno != EINTR)) { close_fd(&op[0]); out_open = 0; }
        }
        if (ei >= 0 && (fds[ei].revents & (POLLIN | POLLHUP | POLLERR))) {
            ssize_t n = read(ep[0], chunk, sizeof(chunk));
            if (n > 0) { if (!buffer_append(&err, chunk, (size_t)n)) { failed = 2; break; } }
            else if (n == 0 || (n < 0 && errno != EINTR)) { close_fd(&ep[0]); err_open = 0; }
        }
    }
    close_fd(&op[0]); close_fd(&ep[0]);
    if (failed) (void)kill(pid, SIGKILL);
    while (waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) { free(out.data); free(err.data); return GS_PROCESS_ERROR_SYSTEM; }
    }
    if (failed) { free(out.data); free(err.data); return failed == 2 ? GS_PROCESS_ERROR_NO_MEMORY : GS_PROCESS_ERROR_SYSTEM; }
    if (out.data == NULL) out.data = calloc(1, 1);
    if (err.data == NULL) err.data = calloc(1, 1);
    if (out.data == NULL || err.data == NULL) { free(out.data); free(err.data); return GS_PROCESS_ERROR_NO_MEMORY; }
    result->stdout_data = out.data; result->stdout_size = out.size;
    result->stderr_data = err.data; result->stderr_size = err.size;
    if (WIFEXITED(status)) result->exit_code = WEXITSTATUS(status);
    else if (WIFSIGNALED(status)) { result->term_signal = WTERMSIG(status); result->exit_code = 128 + result->term_signal; }
    return GS_PROCESS_OK;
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

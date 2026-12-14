#define _GNU_SOURCE
#include "grifo_sandbox/fd_manager.h"

#include <errno.h>
#include <limits.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <unistd.h>

static gs_fd_status_t close_from_fallback(int first_fd)
{
    struct rlimit limit;
    rlim_t max_fd;
    int fd;

    if (getrlimit(RLIMIT_NOFILE, &limit) != 0)
        return GS_FD_ERROR_SYSTEM;

    max_fd = limit.rlim_cur;
    if (max_fd == RLIM_INFINITY) {
        long open_max = sysconf(_SC_OPEN_MAX);
        if (open_max < 0) return GS_FD_ERROR_SYSTEM;
        max_fd = (rlim_t)open_max;
    }
    if (max_fd > (rlim_t)INT_MAX) max_fd = (rlim_t)INT_MAX;

    for (fd = first_fd; (rlim_t)fd < max_fd; ++fd) {
        if (close(fd) != 0 && errno != EBADF && errno != EINTR)
            return GS_FD_ERROR_SYSTEM;
    }
    return GS_FD_OK;
}

gs_fd_status_t gs_fd_close_from(int first_fd)
{
    if (first_fd < 0) return GS_FD_ERROR_INVALID_ARGUMENT;

#if defined(__linux__) && defined(__NR_close_range)
    if (syscall(__NR_close_range, (unsigned int)first_fd, UINT_MAX, 0) == 0)
        return GS_FD_OK;

    /* Older kernels and restrictive syscall filters use the portable fallback. */
    if (errno != ENOSYS && errno != EINVAL && errno != EPERM)
        return GS_FD_ERROR_SYSTEM;
#endif

    return close_from_fallback(first_fd);
}

const char *gs_fd_status_string(gs_fd_status_t status)
{
    switch (status) {
    case GS_FD_OK: return "success";
    case GS_FD_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_FD_ERROR_SYSTEM: return "system call failed";
    default: return "unknown file descriptor status";
    }
}

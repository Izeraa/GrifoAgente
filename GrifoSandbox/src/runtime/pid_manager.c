#define _GNU_SOURCE
#include "grifo_sandbox/pid_manager.h"

#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <string.h>
#include <time.h>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <unistd.h>

static volatile sig_atomic_t gs_pid_received_signal;

static void gs_pid_signal_handler(int signo)
{
    if (gs_pid_received_signal == 0)
        gs_pid_received_signal = signo;
}

static long long gs_pid_now_ms(void)
{
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0)
        return -1;
    return (long long)now.tv_sec * 1000LL + now.tv_nsec / 1000000LL;
}

static void gs_pid_signal_workload(pid_t leader, int signo)
{
    /*
     * PID 1 can signal every other process visible in its PID namespace,
     * including descendants that deliberately left the workload process
     * group. Outside a PID namespace, keep the operation scoped to the
     * dedicated process group; never signal an arbitrary host-wide set.
     */
    if (getpid() == 1) {
        (void)kill(-1, signo);
    } else if (leader > 0) {
        /* Never fall back to a bare PID: it could already have been reused. */
        (void)kill(-leader, signo);
    }
}

static int gs_pid_valid_argv(const char *const argv[])
{
    return argv != NULL && argv[0] != NULL && argv[0][0] != '\0';
}

gs_pid_status_t gs_pid_manager_supervise(
    const char *const argv[],
    const gs_pid_config_t *config,
    gs_pid_result_t *result)
{
#ifdef __linux__
    struct sigaction action, old_term, old_int, old_hup, old_quit;
    pid_t child;
    int child_status = 0, child_done = 0, have_status = 0;
    int shutting_down = 0, sent_kill = 0, no_children = 0;
    unsigned int grace;
    long long shutdown_deadline = 0;

    if (!gs_pid_valid_argv(argv) || config == NULL || result == NULL)
        return GS_PID_ERROR_INVALID_ARGUMENT;

    memset(result, 0, sizeof(*result));
    result->exit_code = -1;
    grace = config->shutdown_grace_ms == 0 ? 1000 : config->shutdown_grace_ms;

    /* As PID 1 this is naturally the reaper; subreaper also makes the
       component testable outside a PID namespace. */
    if (prctl(PR_SET_CHILD_SUBREAPER, 1) != 0)
        return GS_PID_ERROR_SYSTEM;

    memset(&action, 0, sizeof(action));
    action.sa_handler = gs_pid_signal_handler;
    sigemptyset(&action.sa_mask);
    action.sa_flags = 0;
    gs_pid_received_signal = 0;
    if (sigaction(SIGTERM, &action, &old_term) != 0)
        return GS_PID_ERROR_SYSTEM;
    if (sigaction(SIGINT, &action, &old_int) != 0) {
        (void)sigaction(SIGTERM, &old_term, NULL);
        return GS_PID_ERROR_SYSTEM;
    }
    if (sigaction(SIGHUP, &action, &old_hup) != 0) {
        (void)sigaction(SIGINT, &old_int, NULL);
        (void)sigaction(SIGTERM, &old_term, NULL);
        return GS_PID_ERROR_SYSTEM;
    }
    if (sigaction(SIGQUIT, &action, &old_quit) != 0) {
        (void)sigaction(SIGHUP, &old_hup, NULL);
        (void)sigaction(SIGINT, &old_int, NULL);
        (void)sigaction(SIGTERM, &old_term, NULL);
        return GS_PID_ERROR_SYSTEM;
    }

    child = fork();
    if (child < 0) {
        (void)sigaction(SIGQUIT, &old_quit, NULL);
        (void)sigaction(SIGHUP, &old_hup, NULL);
        (void)sigaction(SIGINT, &old_int, NULL);
        (void)sigaction(SIGTERM, &old_term, NULL);
        return GS_PID_ERROR_SYSTEM;
    }
    if (child == 0) {
        struct sigaction defaults;
        (void)setpgid(0, 0);
        memset(&defaults, 0, sizeof(defaults));
        defaults.sa_handler = SIG_DFL;
        sigemptyset(&defaults.sa_mask);
        (void)sigaction(SIGTERM, &defaults, NULL);
        (void)sigaction(SIGINT, &defaults, NULL);
        (void)sigaction(SIGHUP, &defaults, NULL);
        (void)sigaction(SIGQUIT, &defaults, NULL);
        execvp(argv[0], (char *const *)argv);
        _exit(errno == ENOENT ? 127 : 126);
    }

    (void)setpgid(child, child);
    result->workload_pid = child;

    while (!no_children) {
        int status;
        pid_t waited;

        if (gs_pid_received_signal != 0 && !shutting_down) {
            int signo = (int)gs_pid_received_signal;
            shutting_down = 1;
            result->interrupted = signo;
            gs_pid_signal_workload(child, signo);
            {
                long long now = gs_pid_now_ms();
                if (now < 0) {
                    gs_pid_signal_workload(child, SIGKILL);
                    sent_kill = 1;
                } else {
                    shutdown_deadline = now + (long long)grace;
                }
            }
        }

        if (child_done && !shutting_down) {
            shutting_down = 1;
            gs_pid_signal_workload(child, SIGTERM);
            {
                long long now = gs_pid_now_ms();
                if (now < 0) {
                    gs_pid_signal_workload(child, SIGKILL);
                    sent_kill = 1;
                } else {
                    shutdown_deadline = now + (long long)grace;
                }
            }
        }

        if (shutting_down && !sent_kill) {
            long long now = gs_pid_now_ms();
            if (now < 0 || now >= shutdown_deadline) {
                gs_pid_signal_workload(child, SIGKILL);
                sent_kill = 1;
            }
        }

        do {
            waited = waitpid(-1, &status, WNOHANG);
        } while (waited < 0 && errno == EINTR);

        if (waited > 0) {
            if (waited == child) {
                child_done = 1;
                child_status = status;
                have_status = 1;
            }
            continue;
        }
        if (waited < 0) {
            if (errno == ECHILD) {
                no_children = 1;
                break;
            }
            gs_pid_signal_workload(child, SIGKILL);
            (void)sigaction(SIGQUIT, &old_quit, NULL);
            (void)sigaction(SIGHUP, &old_hup, NULL);
            (void)sigaction(SIGINT, &old_int, NULL);
            (void)sigaction(SIGTERM, &old_term, NULL);
            return GS_PID_ERROR_SYSTEM;
        }

        {
            struct timespec pause_time = { 0, 10000000L };
            while (nanosleep(&pause_time, &pause_time) != 0 && errno == EINTR) {
                if (gs_pid_received_signal != 0)
                    break;
            }
        }
    }

    result->descendants_reaped = 1;
    if (have_status) {
        if (WIFEXITED(child_status))
            result->exit_code = WEXITSTATUS(child_status);
        else if (WIFSIGNALED(child_status)) {
            result->term_signal = WTERMSIG(child_status);
            result->exit_code = 128 + result->term_signal;
        }
    }
    (void)sigaction(SIGQUIT, &old_quit, NULL);
    (void)sigaction(SIGHUP, &old_hup, NULL);
    (void)sigaction(SIGINT, &old_int, NULL);
    (void)sigaction(SIGTERM, &old_term, NULL);
    return GS_PID_OK;
#else
    (void)argv;
    (void)config;
    (void)result;
    return GS_PID_ERROR_SYSTEM;
#endif
}

const char *gs_pid_status_string(gs_pid_status_t status)
{
    switch (status) {
    case GS_PID_OK: return "success";
    case GS_PID_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_PID_ERROR_SYSTEM: return "PID supervision failed";
    default: return "unknown PID manager status";
    }
}

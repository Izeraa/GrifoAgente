#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/pid_manager.h"

#include <assert.h>
#include <errno.h>
#include <signal.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <sys/wait.h>


static void test_signal_forwarding_and_descendant_cleanup(void)
{
    char marker[] = "/tmp/grifo-pid-child-XXXXXX";
    int marker_fd = mkstemp(marker);
    int report_pipe[2];
    pid_t supervisor;
    pid_t workload_child = -1;
    int status = 0;
    unsigned int attempt;
    struct {
        int manager_ok;
        int interrupted;
        int descendants_reaped;
    } report = {0, 0, 0};

    assert(marker_fd >= 0);
    close(marker_fd);
    assert(unlink(marker) == 0);
    assert(pipe(report_pipe) == 0);

    supervisor = fork();
    assert(supervisor >= 0);
    if (supervisor == 0) {
        gs_pid_config_t child_config = { 500 };
        gs_pid_result_t child_result = {0};
        char command[512];
        const char *command_argv[4];
        int length;
        close(report_pipe[0]);
        length = snprintf(command, sizeof(command),
                          "sleep 30 & echo $! > '%s'; wait", marker);
        if (length <= 0 || (size_t)length >= sizeof(command))
            _exit(2);
        command_argv[0] = "/bin/sh";
        command_argv[1] = "-c";
        command_argv[2] = command;
        command_argv[3] = NULL;
        report.manager_ok =
            gs_pid_manager_supervise(command_argv, &child_config,
                                     &child_result) == GS_PID_OK;
        report.interrupted = child_result.interrupted;
        report.descendants_reaped = child_result.descendants_reaped;
        if (write(report_pipe[1], &report, sizeof(report)) !=
            (ssize_t)sizeof(report)) _exit(4);
        close(report_pipe[1]);
        _exit(report.manager_ok ? 0 : 3);
    }

    close(report_pipe[1]);
    for (attempt = 0; attempt < 200; ++attempt) {
        FILE *file = fopen(marker, "r");
        if (file != NULL) {
            long value = -1;
            if (fscanf(file, "%ld", &value) == 1 && value > 0)
                workload_child = (pid_t)value;
            fclose(file);
            if (workload_child > 0) break;
        }
        {
            struct timespec pause_time = {0, 10000000L};
            (void)nanosleep(&pause_time, NULL);
        }
    }
    assert(workload_child > 0);
    assert(kill(supervisor, SIGTERM) == 0);

    {
        ssize_t amount;
        do {
            amount = read(report_pipe[0], &report, sizeof(report));
        } while (amount < 0 && errno == EINTR);
        assert(amount == (ssize_t)sizeof(report));
    }
    close(report_pipe[0]);
    {
        pid_t waited;
        do { waited = waitpid(supervisor, &status, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == supervisor);
    }
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
    assert(report.manager_ok == 1);
    assert(report.interrupted == SIGTERM);
    assert(report.descendants_reaped == 1);

    /* The workload's background child shared its process group and must be gone. */
    for (attempt = 0; attempt < 100; ++attempt) {
        if (kill(workload_child, 0) != 0 && errno == ESRCH) break;
        {
            struct timespec pause_time = {0, 10000000L};
            (void)nanosleep(&pause_time, NULL);
        }
    }
    assert(kill(workload_child, 0) != 0 && errno == ESRCH);
    (void)unlink(marker);
}


static void test_sigkill_after_grace_for_ignoring_descendant(void)
{
    char marker[] = "/tmp/grifo-pid-resistant-XXXXXX";
    int marker_fd = mkstemp(marker);
    pid_t resistant_pid = -1;
    const char *command_argv[4];
    char command[512];
    gs_pid_config_t config = { 150 };
    gs_pid_result_t result = {0};
    unsigned int attempt;
    long long started, elapsed;

    assert(marker_fd >= 0);
    close(marker_fd);
    assert(unlink(marker) == 0);

    assert(snprintf(command, sizeof(command),
        "sh -c 'trap : TERM; echo $$ > \"%s\"; while :; do sleep 1; done' & exit 0",
        marker) > 0);
    command_argv[0] = "/bin/sh";
    command_argv[1] = "-c";
    command_argv[2] = command;
    command_argv[3] = NULL;

    started = (long long)time(NULL);
    assert(started >= 0);
    assert(gs_pid_manager_supervise(command_argv, &config, &result) == GS_PID_OK);
    elapsed = (long long)time(NULL) - started;

    {
        FILE *file = fopen(marker, "r");
        if (file != NULL) {
            long value = -1;
            if (fscanf(file, "%ld", &value) == 1 && value > 0)
                resistant_pid = (pid_t)value;
            fclose(file);
        }
    }
    assert(resistant_pid > 0);
    assert(result.descendants_reaped == 1);
    assert(elapsed <= 3);
    for (attempt = 0; attempt < 100; ++attempt) {
        if (kill(resistant_pid, 0) != 0 && errno == ESRCH) break;
        {
            struct timespec pause_time = {0, 10000000L};
            (void)nanosleep(&pause_time, NULL);
        }
    }
    assert(kill(resistant_pid, 0) != 0 && errno == ESRCH);
    (void)unlink(marker);
}


static int run_escaped_descendant_helper(int report_fd)
{
    int ready_pipe[2];
    pid_t child;
    char ready = 'R';
    if (pipe(ready_pipe) != 0) return 2;
    child = fork();
    if (child < 0) return 3;
    if (child == 0) {
        struct timespec delay = {2, 0};
        close(ready_pipe[0]);
        if (setsid() < 0) _exit(4);
        if (signal(SIGTERM, SIG_IGN) == SIG_ERR) _exit(5);
        if (write(ready_pipe[1], &ready, 1) != 1) _exit(6);
        close(ready_pipe[1]);
        while (nanosleep(&delay, &delay) != 0 && errno == EINTR) { }
        ready = 'S';
        if (write(report_fd, &ready, 1) != 1) _exit(8);
        _exit(0);
    }
    close(ready_pipe[1]);
    if (read(ready_pipe[0], &ready, 1) != 1) return 7;
    close(ready_pipe[0]);
    return 0;
}

/*
 * In a real PID namespace, PID 1 must contain descendants even after they
 * call setsid() and leave the workload process group. The child ignores
 * SIGTERM; only namespace-wide escalation should prevent its delayed report.
 */
static void test_pid_namespace_kills_escaped_descendant(const char *self_path)
{
    int report_pipe[2];
    pid_t init_pid;
    int status = 0;
    char fd_text[32];
    char report = 0;
    ssize_t amount;
    gs_pid_config_t config = { 100 };
    gs_pid_result_t result = {0};

    assert(pipe(report_pipe) == 0);
    if (unshare(CLONE_NEWPID) != 0) {
        int denied = errno == EPERM || errno == EACCES || errno == ENOSYS ||
                     errno == EINVAL;
        close(report_pipe[0]);
        close(report_pipe[1]);
        if (denied) {
            puts("SKIP escaped setsid descendant (host denied PID namespace)");
            return;
        }
        assert(!"unshare(CLONE_NEWPID) failed unexpectedly");
    }

    init_pid = fork();
    assert(init_pid >= 0);
    if (init_pid == 0) {
        const char *child_argv[4];
        close(report_pipe[0]);
        (void)snprintf(fd_text, sizeof(fd_text), "%d", report_pipe[1]);
        child_argv[0] = self_path;
        child_argv[1] = "--escaped-descendant-helper";
        child_argv[2] = fd_text;
        child_argv[3] = NULL;
        if (gs_pid_manager_supervise(child_argv, &config, &result) != GS_PID_OK)
            _exit(10);
        close(report_pipe[1]);
        _exit(result.exit_code == 0 && result.descendants_reaped ? 0 : 11);
    }

    close(report_pipe[1]);
    do { amount = read(report_pipe[0], &report, 1); }
    while (amount < 0 && errno == EINTR);
    close(report_pipe[0]);
    {
        pid_t waited;
        do { waited = waitpid(init_pid, &status, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == init_pid);
    }
    assert(amount == 0);
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

int main(int argc, char **argv)
{
    if (argc == 3 && strcmp(argv[1], "--escaped-descendant-helper") == 0) {
        char *end = NULL;
        long fd = strtol(argv[2], &end, 10);
        if (end == argv[2] || *end != '\0' || fd < 0 || fd > 1048576)
            return 12;
        return run_escaped_descendant_helper((int)fd);
    }
    gs_pid_config_t config = GS_PID_CONFIG_INIT;
    gs_pid_result_t result;
    const char *ok[] = { "/bin/sh", "-c", "exit 7", NULL };
    const char *missing[] = { "/definitely/not/a/grifo-command", NULL };
    const char *orphan[] = { "/bin/sh", "-c", "sleep 30 & exit 0", NULL };

    assert(gs_pid_manager_supervise(NULL, &config, &result) ==
           GS_PID_ERROR_INVALID_ARGUMENT);
    assert(gs_pid_manager_supervise(ok, NULL, &result) ==
           GS_PID_ERROR_INVALID_ARGUMENT);
    assert(gs_pid_manager_supervise(ok, &config, NULL) ==
           GS_PID_ERROR_INVALID_ARGUMENT);

    assert(gs_pid_manager_supervise(ok, &config, &result) == GS_PID_OK);
    assert(result.workload_pid > 0);
    assert(result.exit_code == 7);
    assert(result.term_signal == 0);
    assert(result.interrupted == 0);
    assert(result.descendants_reaped == 1);

    config.shutdown_grace_ms = 50;
    assert(gs_pid_manager_supervise(orphan, &config, &result) == GS_PID_OK);
    assert(result.exit_code == 0);
    assert(result.descendants_reaped == 1);

    assert(gs_pid_manager_supervise(missing, &config, &result) == GS_PID_OK);
    assert(result.exit_code == 127);
    assert(result.descendants_reaped == 1);

    test_signal_forwarding_and_descendant_cleanup();
    test_sigkill_after_grace_for_ignoring_descendant();
    test_pid_namespace_kills_escaped_descendant(argv[0]);

    puts("test_pid_manager: all tests passed");
    return 0;
}

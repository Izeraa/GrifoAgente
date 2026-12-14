#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/pid_manager.h"

#include <assert.h>
#include <errno.h>
#include <signal.h>
#include <sched.h>
#include <poll.h>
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



static int run_namespace_hold_helper(int ready_fd, int heartbeat_fd)
{
    char value = 'R';
    struct timespec delay = {0, 500000000L};
    if (write(ready_fd, &value, 1) != 1) return 20;
    close(ready_fd);
    while (nanosleep(&delay, &delay) != 0 && errno == EINTR) { }
    value = 'H';
    if (write(heartbeat_fd, &value, 1) != 1) return 21;
    close(heartbeat_fd);
    for (;;) pause();
}

static int wait_for_byte(int fd, char expected, int timeout_ms)
{
    struct pollfd descriptor;
    char value = 0;
    int ready;
    descriptor.fd = fd;
    descriptor.events = POLLIN | POLLHUP;
    descriptor.revents = 0;
    do { ready = poll(&descriptor, 1, timeout_ms); }
    while (ready < 0 && errno == EINTR);
    if (ready != 1 || !(descriptor.revents & POLLIN)) return 0;
    return read(fd, &value, 1) == 1 && value == expected;
}

static void test_parallel_pid_namespace_independence(const char *self_path)
{
    int ready_a[2], alive_a[2], ready_b[2], alive_b[2];
    pid_t init_a, init_b;
    int status_a = 0, status_b = 0;
    char fd_ready[32], fd_alive[32];
    gs_pid_config_t config = {100};

    assert(pipe(ready_a) == 0);
    assert(pipe(alive_a) == 0);
    assert(pipe(ready_b) == 0);
    assert(pipe(alive_b) == 0);

    if (unshare(CLONE_NEWPID) != 0) {
        int denied = errno == EPERM || errno == EACCES || errno == ENOSYS ||
                     errno == EINVAL;
        close(ready_a[0]); close(ready_a[1]);
        close(alive_a[0]); close(alive_a[1]);
        close(ready_b[0]); close(ready_b[1]);
        close(alive_b[0]); close(alive_b[1]);
        if (denied) {
            puts("SKIP parallel namespace independence (host denied PID namespace)");
            return;
        }
        assert(!"first unshare(CLONE_NEWPID) failed unexpectedly");
    }

    init_a = fork();
    assert(init_a >= 0);
    if (init_a == 0) {
        const char *command[5];
        close(ready_a[0]); close(alive_a[0]);
        close(ready_b[0]); close(ready_b[1]);
        close(alive_b[0]); close(alive_b[1]);
        (void)snprintf(fd_ready, sizeof(fd_ready), "%d", ready_a[1]);
        (void)snprintf(fd_alive, sizeof(fd_alive), "%d", alive_a[1]);
        command[0] = self_path;
        command[1] = "--namespace-hold";
        command[2] = fd_ready;
        command[3] = fd_alive;
        command[4] = NULL;
        {
            gs_pid_result_t result = {0};
            int ok = gs_pid_manager_supervise(command, &config, &result) ==
                         GS_PID_OK &&
                     result.exit_code == 128 + SIGTERM &&
                     result.descendants_reaped;
            close(ready_a[1]); close(alive_a[1]);
            _exit(ok ? 0 : 30);
        }
    }
    close(ready_a[1]); close(alive_a[1]);

    if (unshare(CLONE_NEWPID) != 0) {
        int denied = errno == EPERM || errno == EACCES || errno == ENOSYS ||
                     errno == EINVAL;
        (void)kill(init_a, SIGTERM);
        (void)waitpid(init_a, &status_a, 0);
        close(ready_a[0]); close(alive_a[0]);
        close(ready_b[0]); close(ready_b[1]);
        close(alive_b[0]); close(alive_b[1]);
        if (denied) {
            puts("SKIP parallel namespace independence (second PID namespace denied)");
            return;
        }
        assert(!"second unshare(CLONE_NEWPID) failed unexpectedly");
    }

    init_b = fork();
    assert(init_b >= 0);
    if (init_b == 0) {
        const char *command[5];
        close(ready_b[0]); close(alive_b[0]);
        close(ready_a[0]); close(alive_a[0]);
        (void)snprintf(fd_ready, sizeof(fd_ready), "%d", ready_b[1]);
        (void)snprintf(fd_alive, sizeof(fd_alive), "%d", alive_b[1]);
        command[0] = self_path;
        command[1] = "--namespace-hold";
        command[2] = fd_ready;
        command[3] = fd_alive;
        command[4] = NULL;
        {
            gs_pid_result_t result = {0};
            int ok = gs_pid_manager_supervise(command, &config, &result) ==
                         GS_PID_OK &&
                     result.exit_code == 128 + SIGTERM &&
                     result.descendants_reaped;
            close(ready_b[1]); close(alive_b[1]);
            _exit(ok ? 0 : 31);
        }
    }
    close(ready_b[1]); close(alive_b[1]);

    assert(wait_for_byte(ready_a[0], 'R', 3000));
    assert(wait_for_byte(ready_b[0], 'R', 3000));

    /* Terminate only namespace A. Namespace B must still complete its heartbeat. */
    assert(kill(init_a, SIGTERM) == 0);
    {
        pid_t waited;
        do { waited = waitpid(init_a, &status_a, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == init_a);
    }
    assert(WIFEXITED(status_a) && WEXITSTATUS(status_a) == 0);
    assert(wait_for_byte(alive_b[0], 'H', 3000));
    assert(kill(init_b, 0) == 0);

    assert(kill(init_b, SIGTERM) == 0);
    {
        pid_t waited;
        do { waited = waitpid(init_b, &status_b, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == init_b);
    }
    assert(WIFEXITED(status_b) && WEXITSTATUS(status_b) == 0);

    close(ready_a[0]); close(alive_a[0]);
    close(ready_b[0]); close(alive_b[0]);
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


/*
 * Linux kills every remaining process in a PID namespace when its PID 1 exits.
 * The child announces readiness, then keeps a pipe open and would write a
 * delayed byte if it survived. PID 1 waits for readiness and exits immediately.
 * The host must observe EOF, not the child's delayed byte.
 */
static void test_unexpected_pid1_exit_kills_namespace(void)
{
    int report_pipe[2];
    int ready_pipe[2];
    pid_t init_pid;
    int status = 0;
    struct pollfd descriptor;
    char value = 0;
    char ready = 0;
    ssize_t amount;
    int poll_status;

    assert(pipe(report_pipe) == 0);
    assert(pipe(ready_pipe) == 0);

    if (unshare(CLONE_NEWPID) != 0) {
        int denied = errno == EPERM || errno == EACCES || errno == ENOSYS ||
                     errno == EINVAL;
        close(report_pipe[0]); close(report_pipe[1]);
        close(ready_pipe[0]); close(ready_pipe[1]);
        if (denied) {
            puts("SKIP unexpected PID 1 exit (host denied PID namespace)");
            return;
        }
        assert(!"unshare(CLONE_NEWPID) failed unexpectedly");
    }

    init_pid = fork();
    assert(init_pid >= 0);
    if (init_pid == 0) {
        pid_t child;
        close(report_pipe[0]);
        child = fork();
        if (child < 0) _exit(40);
        if (child == 0) {
            struct timespec delay = {0, 700000000L};
            close(ready_pipe[0]);
            ready = 'R';
            if (write(ready_pipe[1], &ready, 1) != 1) _exit(41);
            close(ready_pipe[1]);
            while (nanosleep(&delay, &delay) != 0 && errno == EINTR) { }
            ready = 'L';
            if (write(report_pipe[1], &ready, 1) != 1) _exit(42);
            _exit(0);
        }

        close(report_pipe[1]);
        close(ready_pipe[1]);
        do { amount = read(ready_pipe[0], &ready, 1); }
        while (amount < 0 && errno == EINTR);
        close(ready_pipe[0]);
        _exit(amount == 1 && ready == 'R' ? 0 : 43);
    }

    close(report_pipe[1]);
    close(ready_pipe[0]);
    close(ready_pipe[1]);
    {
        pid_t waited;
        do { waited = waitpid(init_pid, &status, 0); }
        while (waited < 0 && errno == EINTR);
        assert(waited == init_pid);
    }
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);

    descriptor.fd = report_pipe[0];
    descriptor.events = POLLIN | POLLHUP;
    descriptor.revents = 0;
    do { poll_status = poll(&descriptor, 1, 2000); }
    while (poll_status < 0 && errno == EINTR);
    assert(poll_status == 1);
    assert(descriptor.revents & (POLLIN | POLLHUP));
    do { amount = read(report_pipe[0], &value, 1); }
    while (amount < 0 && errno == EINTR);
    close(report_pipe[0]);
    assert(amount == 0);
}

int main(int argc, char **argv)
{
    if (argc == 4 && strcmp(argv[1], "--namespace-hold") == 0) {
        char *ready_end = NULL, *alive_end = NULL;
        long ready_fd = strtol(argv[2], &ready_end, 10);
        long alive_fd = strtol(argv[3], &alive_end, 10);
        if (ready_end == argv[2] || *ready_end != '\0' ||
            alive_end == argv[3] || *alive_end != '\0' ||
            ready_fd < 0 || ready_fd > 1048576 ||
            alive_fd < 0 || alive_fd > 1048576)
            return 22;
        return run_namespace_hold_helper((int)ready_fd, (int)alive_fd);
    }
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
    test_unexpected_pid1_exit_kills_namespace();
    test_parallel_pid_namespace_independence(argv[0]);

    puts("test_pid_manager: all tests passed");
    return 0;
}

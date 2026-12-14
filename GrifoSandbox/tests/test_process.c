#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/process.h"
#include "grifo_sandbox/filesystem.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <errno.h>
#include <unistd.h>
#include <sys/wait.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sched.h>
#include <dirent.h>
#include <ctype.h>
#include <sys/prctl.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sched.h>

static void run_parallel_pid_namespace_worker(void)
{
    const char *argv[] = {
        "/bin/sh", "-c", "test \"$$\" -gt 1 && sleep 1", NULL
    };
    gs_namespace_config_t namespaces = { GS_NAMESPACE_PID };
    gs_process_spec_t spec = { argv, NULL, 5000, 0 };
    gs_process_result_t result = {0};
    gs_process_status_t status = gs_process_run_with_namespaces(
        &spec, NULL, &namespaces, &result);
    int exit_code = result.exit_code;
    int ok = status == GS_PROCESS_OK && exit_code == 0;
    gs_process_result_free(&result);
    _exit(ok ? 0 : (status == GS_PROCESS_OK && exit_code == 125 ? 125 : 1));
}

/*
 * Exercise procfs visibility from PID 1 in two independent PID namespaces.
 * The peer PID is an ancestor-namespace supervisor and must not appear in
 * either namespace's procfs view. Exit 125 is reserved for host permission
 * or kernel support restrictions; other failures remain test failures.
 */
static int procfs_has_comm(const char *expected, const char *forbidden)
{
    DIR *directory = opendir("/proc");
    struct dirent *entry;
    int found_expected = 0;
    int found_forbidden = 0;

    if (directory == NULL) return -1;
    while ((entry = readdir(directory)) != NULL) {
        char path[128];
        char comm[64];
        char *newline;
        FILE *file;

        if (!isdigit((unsigned char)entry->d_name[0])) continue;
        if (snprintf(path, sizeof(path), "/proc/%s/comm",
                     entry->d_name) <= 0)
            continue;
        file = fopen(path, "r");
        if (file == NULL) continue;
        if (fgets(comm, sizeof(comm), file) != NULL) {
            newline = strchr(comm, '\n');
            if (newline != NULL) *newline = '\0';
            if (strcmp(comm, expected) == 0) found_expected = 1;
            if (strcmp(comm, forbidden) == 0) found_forbidden = 1;
        }
        fclose(file);
    }
    closedir(directory);
    return found_expected && !found_forbidden;
}

/*
 * Each namespace gives its PID 1 a unique comm name. Its procfs view must
 * contain its own identity and must not contain the peer namespace identity.
 */
static void run_parallel_procfs_worker(int index)
{
    static const char *const identities[] = {
        "grifo_hive_A", "grifo_hive_B"
    };
    const char *own_identity;
    const char *peer_identity;
    pid_t init_pid;
    int status = 0;

    if (index < 0 || index > 1) _exit(1);
    own_identity = identities[index];
    peer_identity = identities[1 - index];

    if (unshare(CLONE_NEWNS | CLONE_NEWPID) != 0)
        _exit((errno == EPERM || errno == EACCES || errno == ENOSYS ||
               errno == EINVAL) ? 125 : 1);
    if (mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL) != 0)
        _exit((errno == EPERM || errno == EACCES) ? 125 : 1);

    init_pid = fork();
    if (init_pid < 0) _exit(1);
    if (init_pid == 0) {
        struct stat st;
        int visible;

        if (getpid() != 1) _exit(1);
        if (prctl(PR_SET_NAME, (unsigned long)own_identity, 0, 0, 0) != 0)
            _exit(1);
        if (gs_filesystem_mount_proc() != GS_FILESYSTEM_OK)
            _exit((errno == EPERM || errno == EACCES) ? 125 : 1);
        if (stat("/proc/1", &st) != 0 || stat("/proc/self", &st) != 0)
            _exit(1);

        visible = procfs_has_comm(own_identity, peer_identity);
        _exit(visible == 1 ? 0 : 1);
    }

    {
        pid_t waited;
        do { waited = waitpid(init_pid, &status, 0); }
        while (waited < 0 && errno == EINTR);
        if (waited != init_pid) _exit(1);
    }
    if (WIFEXITED(status)) _exit(WEXITSTATUS(status));
    _exit(1);
}

int main(void)
{
    gs_process_result_t result = {0};
    gs_resource_group_t inactive_group = GS_RESOURCE_GROUP_INIT;
    gs_namespace_config_t empty_ns = GS_NAMESPACE_CONFIG_INIT;
    gs_namespace_config_t invalid_ns = { 1u << 31 };
    gs_user_namespace_config_t invalid_user_ns = { 0, 0, 0, 0, 0, 1 };
    const char *echo[] = {"/bin/echo", "Grifo Sandbox", NULL};
    const char *both[] = {"/bin/sh", "-c", "printf out; printf err >&2; exit 7", NULL};
    const char *sleep_cmd[] = {"/bin/sh", "-c", "sleep 2", NULL};
    const char *closed_pipes_sleep[] = {"/bin/sh", "-c", "exec 1>&- 2>&-; sleep 2", NULL};
    const char *large[] = {"/bin/sh", "-c", "printf 1234567890", NULL};
    const char *check_pid1_parent[] = {"/bin/sh", "-c", "test \"$PPID\" -eq 1", NULL};
    gs_namespace_config_t pid_ns = { GS_NAMESPACE_PID };
    gs_process_spec_t spec = {echo, NULL, 0, 0};
    gs_security_config_t security = {
        GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_DROP_CAPABILITIES |
        GS_SECURITY_RESTRICT_SYSCALLS
    };
    gs_security_config_t invalid_security = { GS_SECURITY_RESTRICT_SYSCALLS };

    assert(gs_security_config_validate(&security) == GS_SECURITY_OK);
    assert(gs_security_config_validate(&invalid_security) ==
           GS_SECURITY_ERROR_INVALID_ARGUMENT);
    assert(gs_security_config_validate(NULL) == GS_SECURITY_ERROR_INVALID_ARGUMENT);
    assert(gs_namespace_config_validate(&empty_ns) == GS_NAMESPACE_OK);
    assert(gs_namespace_config_validate(&invalid_ns) == GS_NAMESPACE_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_with_namespaces(&spec, NULL, &invalid_ns, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_with_user_namespace(&spec, NULL, &empty_ns,
                                               &invalid_user_ns, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_with_user_namespace(&spec, NULL, &empty_ns,
                                               NULL, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run(NULL, &result) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run(&spec, NULL) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_in_group(&spec, NULL, &result) == GS_PROCESS_ERROR_INVALID_ARGUMENT);
    assert(gs_process_run_in_group(&spec, &inactive_group, &result) ==
           GS_PROCESS_ERROR_INVALID_ARGUMENT);

    /* A fake cgroup directory must fail closed without running the command. */
    {
        char directory[] = "/tmp/grifo-process-test-XXXXXX";
        char marker[256], command[512];
        const char *guarded_argv[4];
        gs_resource_group_t fake_group = GS_RESOURCE_GROUP_INIT;
        assert(mkdtemp(directory) != NULL);
        assert(snprintf(marker, sizeof(marker), "%s/should-not-exist", directory) > 0);
        assert(snprintf(command, sizeof(command), "printf launched > '%s'", marker) > 0);
        guarded_argv[0] = "/bin/sh"; guarded_argv[1] = "-c";
        guarded_argv[2] = command; guarded_argv[3] = NULL;
        fake_group.group_fd = open(directory, O_RDONLY | O_DIRECTORY);
        fake_group.active = 1;
        assert(fake_group.group_fd >= 0);
        spec.argv = guarded_argv;
        assert(gs_process_run_in_group(&spec, &fake_group, &result) == GS_PROCESS_ERROR_SYSTEM);
        assert(access(marker, F_OK) != 0);
        close(fake_group.group_fd);
        assert(rmdir(directory) == 0);
    }

    /* Filesystem pipeline: unsupported namespace policy must fail closed. */
    {
        char rootfs[] = "/tmp/grifo-process-fs-XXXXXX";
        const char *touch_cmd[] = {"/bin/sh", "-c", "printf ready > marker", NULL};
        gs_namespace_config_t mount_ns = { GS_NAMESPACE_MOUNT };
        gs_user_namespace_config_t user_ns = {
            0, (unsigned int)geteuid(), 1,
            0, (unsigned int)getegid(), 1
        };
        gs_filesystem_config_t fs = { rootfs, NULL, NULL, 0, 0 };
        char marker[256];

        assert(mkdtemp(rootfs) != NULL);
        fs.mount_proc = 1;
        assert(gs_process_run_with_filesystem(&spec, NULL, &mount_ns,
                                               NULL, &fs, &result) ==
               GS_PROCESS_ERROR_INVALID_ARGUMENT);
        fs.mount_proc = 0;
        assert(snprintf(marker, sizeof(marker), "%s/marker", rootfs) > 0);
        spec.argv = touch_cmd;
        spec.working_directory = NULL;
        assert(gs_process_run_with_filesystem(&spec, NULL, &mount_ns,
                                               &user_ns, &fs, &result) ==
               GS_PROCESS_OK);
        /* Namespace/pivot denial exits before exec (125); a successful pivot
           into this intentionally empty rootfs cannot find /bin/sh (127). */
        assert(result.exit_code == 125 || result.exit_code == 127);
        assert(access(marker, F_OK) != 0);
        gs_process_result_free(&result);
        assert(rmdir(rootfs) == 0);
        spec.working_directory = NULL;
    }

    /* An intentionally inheritable host descriptor must not cross exec. */
    {
        int host_fd = open("/dev/null", O_RDONLY);
        char command[160];
        const char *check_fd[4];
        assert(host_fd >= 3);
        assert(fcntl(host_fd, F_SETFD, 0) == 0);
        assert(snprintf(command, sizeof(command),
                        "test ! -e /proc/self/fd/%d", host_fd) > 0);
        check_fd[0] = "/bin/sh";
        check_fd[1] = "-c";
        check_fd[2] = command;
        check_fd[3] = NULL;
        spec.argv = check_fd;
        assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
        assert(result.exit_code == 0);
        gs_process_result_free(&result);
        close(host_fd);
    }

    /* Profile Manager resolves implemented profiles and rejects future ones. */
    {
        gs_security_config_t resolved = { 0x80000000u };
        gs_security_config_t custom = { GS_SECURITY_NO_NEW_PRIVS };
        gs_security_config_t before = resolved;

        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_CUSTOM,
                                           &custom, &resolved) == GS_SECURITY_OK);
        assert(resolved.flags == custom.flags);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_MINIMAL,
                                           NULL, &resolved) == GS_SECURITY_OK);
        assert(resolved.flags == (GS_SECURITY_NO_NEW_PRIVS |
                                  GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL));
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_SHELL,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_UNSUPPORTED_PROFILE);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_DEVELOPMENT,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_UNSUPPORTED_PROFILE);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_NETWORK,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_UNSUPPORTED_PROFILE);
        assert(gs_security_profile_resolve((gs_security_profile_t)99,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_CUSTOM,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_MINIMAL,
                                           &custom, &resolved) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_MINIMAL,
                                           NULL, NULL) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_CUSTOM,
                                           &(gs_security_config_t){GS_SECURITY_RESTRICT_SYSCALLS},
                                           &resolved) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_SHELL,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_UNSUPPORTED_PROFILE);
        /* Unsupported profile resolution must not mutate the output. */
        resolved = before;
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_NETWORK,
                                           NULL, &resolved) ==
               GS_SECURITY_ERROR_UNSUPPORTED_PROFILE);
        assert(resolved.flags == before.flags);
        assert(strcmp(gs_security_profile_string(GS_SECURITY_PROFILE_MINIMAL),
                      "minimal") == 0);
    }

    /* The minimal allowlist is default-deny and remains opt-in. */
    {
        gs_security_config_t allowlist = { 0 };
        gs_security_config_t conflicting = {
            GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_RESTRICT_SYSCALLS |
            GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL
        };
        const char *true_cmd[] = { "/bin/true", NULL };
        assert(gs_security_profile_resolve(GS_SECURITY_PROFILE_MINIMAL,
                                           NULL, &allowlist) == GS_SECURITY_OK);
        assert(gs_security_config_validate(&allowlist) == GS_SECURITY_OK);
        assert(gs_security_config_validate(&conflicting) ==
               GS_SECURITY_ERROR_INVALID_ARGUMENT);
        spec.argv = true_cmd;
        assert(gs_process_run_with_security(&spec, NULL, NULL, NULL,
                                            &allowlist, &result) == GS_PROCESS_OK);
        assert(result.exit_code == 0);
        gs_process_result_free(&result);
    }

    /* Security controls are independently observable through procfs. */
    {
        gs_security_config_t nnp = { GS_SECURITY_NO_NEW_PRIVS };
        gs_security_config_t caps = {
            GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_DROP_CAPABILITIES
        };
        gs_security_config_t seccomp = {
            GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_RESTRICT_SYSCALLS
        };
        const char *check_nnp[] = {
            "/bin/sh", "-c",
            "grep -q '^NoNewPrivs:[[:space:]]*1$' /proc/self/status", NULL
        };
        const char *check_caps[] = {
            "/bin/sh", "-c",
            "grep -q '^CapEff:[[:space:]]*0000000000000000$' /proc/self/status && "
            "grep -q '^CapAmb:[[:space:]]*0000000000000000$' /proc/self/status", NULL
        };
        const char *check_seccomp[] = {
            "/bin/sh", "-c",
            "grep -q '^Seccomp:[[:space:]]*2$' /proc/self/status", NULL
        };
        spec.argv = check_nnp;
        assert(gs_process_run_with_security(&spec, NULL, NULL, NULL,
                                            &nnp, &result) == GS_PROCESS_OK);
        assert(result.exit_code == 0);
        gs_process_result_free(&result);

        spec.argv = check_caps;
        assert(gs_process_run_with_security(&spec, NULL, NULL, NULL,
                                            &caps, &result) == GS_PROCESS_OK);
        assert(result.exit_code == 0);
        gs_process_result_free(&result);

        spec.argv = check_seccomp;
        assert(gs_process_run_with_security(&spec, NULL, NULL, NULL,
                                            &seccomp, &result) == GS_PROCESS_OK);
        assert(result.exit_code == 0);
        gs_process_result_free(&result);
    }

    spec.argv = echo;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 0 && result.term_signal == 0);
    assert(strcmp(result.stdout_data, "Grifo Sandbox\n") == 0);
    assert(result.stderr_size == 0 && !result.timed_out && !result.output_truncated);
    gs_process_result_free(&result);

    spec.argv = both;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.exit_code == 7);
    assert(strcmp(result.stdout_data, "out") == 0 && strcmp(result.stderr_data, "err") == 0);
    gs_process_result_free(&result);

    spec.argv = large; spec.max_output_bytes = 5;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.stdout_size == 5 && strcmp(result.stdout_data, "12345") == 0);
    assert(result.output_truncated);
    gs_process_result_free(&result);

    spec.argv = sleep_cmd; spec.max_output_bytes = 0; spec.timeout_ms = 100;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK);
    assert(result.timed_out && result.term_signal != 0);
    gs_process_result_free(&result);

    spec.argv = closed_pipes_sleep;
    assert(gs_process_run(&spec, &result) == GS_PROCESS_OK && result.timed_out);
    gs_process_result_free(&result);

    /*
     * PID namespace integration: the workload must see the Grifo init as
     * its parent (PID 1). Exit 125 means the host denied namespace creation.
     */
    spec.argv = check_pid1_parent;
    assert(gs_process_run_with_namespaces(&spec, NULL, &pid_ns, &result) ==
           GS_PROCESS_OK);
    if (result.exit_code == 125) {
        puts("test_process: SKIP PID namespace (kernel/host denied unshare)");
    } else {
        assert(result.exit_code == 0);
        puts("test_process: PID namespace init/reaper integration passed");
    }
    gs_process_result_free(&result);

    /* Run two PID namespaces concurrently. Each workload must be inside its
       own namespace while both outer supervisors remain alive at once. */
    {
        pid_t workers[2];
        int statuses[2] = {0, 0};
        size_t i;
        for (i = 0; i < 2; ++i) {
            workers[i] = fork();
            assert(workers[i] >= 0);
            if (workers[i] == 0) run_parallel_pid_namespace_worker();
        }
        for (i = 0; i < 2; ++i) {
            pid_t waited;
            do { waited = waitpid(workers[i], &statuses[i], 0); }
            while (waited < 0 && errno == EINTR);
            assert(waited == workers[i]);
        }
        if ((WIFEXITED(statuses[0]) && WEXITSTATUS(statuses[0]) == 125) ||
            (WIFEXITED(statuses[1]) && WEXITSTATUS(statuses[1]) == 125)) {
            puts("test_process: SKIP parallel PID namespaces (kernel/host denied unshare)");
        } else {
            assert(WIFEXITED(statuses[0]) && WEXITSTATUS(statuses[0]) == 0);
            assert(WIFEXITED(statuses[1]) && WEXITSTATUS(statuses[1]) == 0);
            puts("test_process: parallel PID namespaces passed");
        }
    }

    /*
     * Run two PID + mount namespaces concurrently. Their PID 1 processes
     * advertise distinct comm names; each private procfs must show its own
     * identity and never the identity assigned to the peer.
     */
    {
        pid_t workers[2];
        int statuses[2] = {0, 0};
        size_t i;

        for (i = 0; i < 2; ++i) {
            workers[i] = fork();
            assert(workers[i] >= 0);
            if (workers[i] == 0)
                run_parallel_procfs_worker((int)i);
        }

        for (i = 0; i < 2; ++i) {
            pid_t waited;
            do { waited = waitpid(workers[i], &statuses[i], 0); }
            while (waited < 0 && errno == EINTR);
            assert(waited == workers[i]);
        }

        if ((WIFEXITED(statuses[0]) && WEXITSTATUS(statuses[0]) == 125) ||
            (WIFEXITED(statuses[1]) && WEXITSTATUS(statuses[1]) == 125)) {
            puts("test_process: SKIP parallel procfs isolation (host denied namespace/mount)");
        } else {
            assert(WIFEXITED(statuses[0]) && WEXITSTATUS(statuses[0]) == 0);
            assert(WIFEXITED(statuses[1]) && WEXITSTATUS(statuses[1]) == 0);
            puts("test_process: parallel procfs identity isolation passed");
        }
    }

    puts("test_process: all tests passed");
    return 0;
}

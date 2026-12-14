#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/process.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <errno.h>
#include <unistd.h>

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
        gs_filesystem_config_t fs = { rootfs, NULL, NULL, 0 };
        char marker[256];

        assert(mkdtemp(rootfs) != NULL);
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

    /* The minimal allowlist is default-deny and remains opt-in. */
    {
        gs_security_config_t allowlist = {
            GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL
        };
        gs_security_config_t conflicting = {
            GS_SECURITY_NO_NEW_PRIVS | GS_SECURITY_RESTRICT_SYSCALLS |
            GS_SECURITY_SECCOMP_ALLOWLIST_MINIMAL
        };
        const char *true_cmd[] = { "/bin/true", NULL };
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

    puts("test_process: all tests passed");
    return 0;
}
 /proc/self/status && "
            "grep -q '^CapAmb:[[:space:]]*0000000000000000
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

    puts("test_process: all tests passed");
    return 0;
}
 /proc/self/status", NULL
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

    puts("test_process: all tests passed");
    return 0;
}

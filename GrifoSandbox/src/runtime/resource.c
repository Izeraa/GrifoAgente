#define _POSIX_C_SOURCE 200809L
#include "grifo_sandbox/resource.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <sys/stat.h>
#include <unistd.h>

static int valid_name(const char *name)
{
    size_t i, length;
    if (name == NULL) return 0;
    length = strlen(name);
    if (length == 0 || length >= 128 ||
        strcmp(name, ".") == 0 || strcmp(name, "..") == 0)
        return 0;
    for (i = 0; i < length; ++i) {
        unsigned char ch = (unsigned char)name[i];
        if (!((ch >= 'a' && ch <= 'z') ||
              (ch >= 'A' && ch <= 'Z') ||
              (ch >= '0' && ch <= '9') || ch == '_' || ch == '-'))
            return 0;
    }
    return 1;
}

static int write_control(int dir_fd, const char *file_name, const char *value)
{
    int fd;
    size_t length = strlen(value), offset = 0;
    fd = openat(dir_fd, file_name, O_WRONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) return 0;
    while (offset < length) {
        ssize_t amount = write(fd, value + offset, length - offset);
        if (amount < 0 && errno == EINTR) continue;
        if (amount <= 0) {
            (void)close(fd);
            return 0;
        }
        offset += (size_t)amount;
    }
    if (close(fd) != 0) return 0;
    return 1;
}

static int read_control(int dir_fd, const char *file_name,
                        char *buffer, size_t capacity)
{
    int fd;
    size_t used = 0;
    if (capacity < 2) return 0;
    fd = openat(dir_fd, file_name, O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) return 0;
    while (used < capacity - 1) {
        ssize_t amount = read(fd, buffer + used, capacity - 1 - used);
        if (amount < 0 && errno == EINTR) continue;
        if (amount < 0) {
            (void)close(fd);
            return 0;
        }
        if (amount == 0) break;
        used += (size_t)amount;
    }
    (void)close(fd);
    buffer[used] = '\0';
    return used > 0;
}

static int parse_u64(const char *text, uint64_t *value)
{
    char *end;
    unsigned long long parsed;
    errno = 0;
    if (text == NULL || text[0] < '0' || text[0] > '9') return 0;
    parsed = strtoull(text, &end, 10);
    if (errno != 0 || end == text) return 0;
    while (*end == ' ' || *end == '\n' || *end == '\t') ++end;
    if (*end != '\0') return 0;
    *value = (uint64_t)parsed;
    return 1;
}

static int read_key_value_u64(int dir_fd, const char *file_name,
                              const char *key, uint64_t *value)
{
    char buffer[4096], name[64];
    char *line, *save = NULL;
    if (!read_control(dir_fd, file_name, buffer, sizeof(buffer))) return 0;
    for (line = strtok_r(buffer, "\n", &save); line != NULL;
         line = strtok_r(NULL, "\n", &save)) {
        unsigned long long parsed;
        if (sscanf(line, "%63s %llu", name, &parsed) == 2 &&
            strcmp(name, key) == 0) {
            *value = (uint64_t)parsed;
            return 1;
        }
    }
    return 0;
}

gs_resource_status_t gs_resource_group_create(const char *root_path,
                                               const char *name,
                                               gs_resource_group_t *group)
{
    int root_fd, group_fd, controllers_fd;
    if (root_path == NULL || root_path[0] == '\0' ||
        !valid_name(name) || group == NULL)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    group->root_fd = -1;
    group->group_fd = -1;
    group->name[0] = '\0';
    group->active = 0;

    root_fd = open(root_path, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
    if (root_fd < 0) return GS_RESOURCE_ERROR_SYSTEM;
    controllers_fd = openat(root_fd, "cgroup.controllers",
                            O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (controllers_fd < 0) {
        (void)close(root_fd);
        return GS_RESOURCE_ERROR_SYSTEM;
    }
    (void)close(controllers_fd);

    if (mkdirat(root_fd, name, 0750) != 0) {
        (void)close(root_fd);
        return GS_RESOURCE_ERROR_SYSTEM;
    }
    group_fd = openat(root_fd, name,
                      O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
    if (group_fd < 0) {
        (void)unlinkat(root_fd, name, AT_REMOVEDIR);
        (void)close(root_fd);
        return GS_RESOURCE_ERROR_SYSTEM;
    }

    group->root_fd = root_fd;
    group->group_fd = group_fd;
    (void)snprintf(group->name, sizeof(group->name), "%s", name);
    group->active = 1;
    return GS_RESOURCE_OK;
}

gs_resource_status_t gs_resource_group_set_limits(gs_resource_group_t *group,
                                                   const gs_resource_limits_t *limits)
{
    char memory_value[32], cpu_value[64];
    uint64_t period;
    if (group == NULL || limits == NULL || !group->active ||
        group->group_fd < 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    period = limits->cpu_period_us == 0 ? 100000 : limits->cpu_period_us;
    if (period < 1000 || period > 1000000 ||
        limits->cpu_quota_us > 1000000000000ULL)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    if (limits->memory_max_bytes == 0)
        (void)snprintf(memory_value, sizeof(memory_value), "max");
    else
        (void)snprintf(memory_value, sizeof(memory_value), "%llu",
                       (unsigned long long)limits->memory_max_bytes);

    if (limits->cpu_quota_us == 0)
        (void)snprintf(cpu_value, sizeof(cpu_value), "max %llu",
                       (unsigned long long)period);
    else
        (void)snprintf(cpu_value, sizeof(cpu_value), "%llu %llu",
                       (unsigned long long)limits->cpu_quota_us,
                       (unsigned long long)period);

    if (!write_control(group->group_fd, "memory.max", memory_value))
        return GS_RESOURCE_ERROR_SYSTEM;
    if (!write_control(group->group_fd, "cpu.max", cpu_value))
        return GS_RESOURCE_ERROR_SYSTEM;
    return GS_RESOURCE_OK;
}

gs_resource_status_t gs_resource_group_attach(gs_resource_group_t *group,
                                               pid_t process_id)
{
    char value[32];
    if (group == NULL || !group->active || group->group_fd < 0 ||
        process_id <= 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;
    (void)snprintf(value, sizeof(value), "%ld", (long)process_id);
    return write_control(group->group_fd, "cgroup.procs", value)
               ? GS_RESOURCE_OK : GS_RESOURCE_ERROR_SYSTEM;
}

gs_resource_status_t gs_resource_group_kill(gs_resource_group_t *group)
{
    int fd;
    size_t offset = 0;
    static const char value[] = "1";

    if (group == NULL || !group->active || group->group_fd < 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    fd = openat(group->group_fd, "cgroup.kill",
                O_WRONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) {
        if (errno == ENOENT || errno == EOPNOTSUPP || errno == ENODEV)
            return GS_RESOURCE_ERROR_UNSUPPORTED;
        return GS_RESOURCE_ERROR_SYSTEM;
    }
    while (offset < sizeof(value) - 1) {
        ssize_t amount = write(fd, value + offset, sizeof(value) - 1 - offset);
        if (amount < 0 && errno == EINTR) continue;
        if (amount <= 0) {
            int saved_errno = errno;
            (void)close(fd);
            if (saved_errno == EOPNOTSUPP || saved_errno == ENODEV ||
                saved_errno == EINVAL)
                return GS_RESOURCE_ERROR_UNSUPPORTED;
            return GS_RESOURCE_ERROR_SYSTEM;
        }
        offset += (size_t)amount;
    }
    if (close(fd) != 0) return GS_RESOURCE_ERROR_SYSTEM;
    return GS_RESOURCE_OK;
}

gs_resource_status_t gs_resource_group_get_stats(gs_resource_group_t *group,
                                                  gs_resource_stats_t *stats)
{
    char value[128];
    uint64_t memory, cpu, oom = 0, oom_kill = 0;
    if (group == NULL || stats == NULL || !group->active ||
        group->group_fd < 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    if (!read_control(group->group_fd, "memory.current", value, sizeof(value)) ||
        !parse_u64(value, &memory) ||
        !read_key_value_u64(group->group_fd, "cpu.stat", "usage_usec", &cpu))
        return GS_RESOURCE_ERROR_SYSTEM;

    (void)read_key_value_u64(group->group_fd, "memory.events", "oom", &oom);
    (void)read_key_value_u64(group->group_fd, "memory.events", "oom_kill", &oom_kill);
    stats->memory_current_bytes = memory;
    stats->cpu_usage_usec = cpu;
    stats->oom_events = oom;
    stats->oom_kill_events = oom_kill;
    return GS_RESOURCE_OK;
}

static long long resource_monotonic_ms(void)
{
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0) return -1;
    return (long long)now.tv_sec * 1000LL + now.tv_nsec / 1000000LL;
}

static gs_resource_status_t resource_group_populated(
    gs_resource_group_t *group, int *populated)
{
    int fd;
    char buffer[256];
    ssize_t amount;
    char *line, *save = NULL;

    fd = openat(group->group_fd, "cgroup.events",
                O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) return GS_RESOURCE_ERROR_SYSTEM;
    do { amount = read(fd, buffer, sizeof(buffer) - 1); }
    while (amount < 0 && errno == EINTR);
    if (close(fd) != 0 && amount >= 0) return GS_RESOURCE_ERROR_SYSTEM;
    if (amount <= 0) return GS_RESOURCE_ERROR_SYSTEM;
    buffer[amount] = '\\0';

    for (line = strtok_r(buffer, "\\n", &save); line != NULL;
         line = strtok_r(NULL, "\\n", &save)) {
        int value;
        if (sscanf(line, "populated %d", &value) == 1 &&
            (value == 0 || value == 1)) {
            *populated = value;
            return GS_RESOURCE_OK;
        }
    }
    return GS_RESOURCE_ERROR_SYSTEM;
}

gs_resource_status_t gs_resource_group_wait_empty(gs_resource_group_t *group,
                                                    unsigned int timeout_ms)
{
    long long deadline;
    if (group == NULL || !group->active || group->group_fd < 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    deadline = resource_monotonic_ms();
    if (deadline < 0) return GS_RESOURCE_ERROR_SYSTEM;
    deadline += (long long)timeout_ms;

    for (;;) {
        int populated = 1;
        gs_resource_status_t status =
            resource_group_populated(group, &populated);
        long long now;
        struct timespec pause_time = { 0, 10000000L };

        if (status != GS_RESOURCE_OK) return status;
        if (!populated) return GS_RESOURCE_OK;

        now = resource_monotonic_ms();
        if (now < 0) return GS_RESOURCE_ERROR_SYSTEM;
        if (now >= deadline) return GS_RESOURCE_ERROR_TIMEOUT;

        while (nanosleep(&pause_time, &pause_time) != 0 && errno == EINTR) { }
    }
}

gs_resource_status_t gs_resource_group_destroy(gs_resource_group_t *group)
{
    if (group == NULL || !group->active || group->root_fd < 0 ||
        group->group_fd < 0)
        return GS_RESOURCE_ERROR_INVALID_ARGUMENT;

    if (unlinkat(group->root_fd, group->name, AT_REMOVEDIR) != 0)
        return GS_RESOURCE_ERROR_SYSTEM;
    (void)close(group->group_fd);
    group->group_fd = -1;
    (void)close(group->root_fd);
    group->root_fd = -1;
    group->name[0] = '\0';
    group->active = 0;
    return GS_RESOURCE_OK;
}

const char *gs_resource_status_string(gs_resource_status_t status)
{
    switch (status) {
    case GS_RESOURCE_OK: return "success";
    case GS_RESOURCE_ERROR_INVALID_ARGUMENT: return "invalid argument";
    case GS_RESOURCE_ERROR_SYSTEM: return "system call failed or cgroup permission denied";
    case GS_RESOURCE_ERROR_NO_MEMORY: return "out of memory";
    case GS_RESOURCE_ERROR_UNSUPPORTED: return "cgroup.kill is not supported";
    case GS_RESOURCE_ERROR_TIMEOUT: return "resource group is still populated";
    default: return "unknown resource status";
    }
}

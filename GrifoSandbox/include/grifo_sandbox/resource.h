#ifndef GRIFO_SANDBOX_RESOURCE_H
#define GRIFO_SANDBOX_RESOURCE_H

#include <stdint.h>
#include <sys/types.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_resource_status {
    GS_RESOURCE_OK = 0,
    GS_RESOURCE_ERROR_INVALID_ARGUMENT,
    GS_RESOURCE_ERROR_SYSTEM,
    GS_RESOURCE_ERROR_NO_MEMORY,
    GS_RESOURCE_ERROR_UNSUPPORTED,
    GS_RESOURCE_ERROR_TIMEOUT
} gs_resource_status_t;

/* Values set to zero are unlimited. CPU period defaults to 100000 us. */
typedef struct gs_resource_limits {
    uint64_t memory_max_bytes;
    uint64_t cpu_quota_us;
    uint64_t cpu_period_us;
} gs_resource_limits_t;

typedef struct gs_resource_stats {
    uint64_t memory_current_bytes;
    uint64_t cpu_usage_usec;
    uint64_t oom_events;
    uint64_t oom_kill_events;
} gs_resource_stats_t;

/*
 * A resource group is a child cgroup of a caller-provided delegated cgroup-v2
 * directory. Treat this structure as owned by the Resource Manager; do not
 * modify its fields directly. Initialize it with GS_RESOURCE_GROUP_INIT.
 */
typedef struct gs_resource_group {
    int root_fd;
    int group_fd;
    char name[128];
    int active;
} gs_resource_group_t;

#define GS_RESOURCE_GROUP_INIT { -1, -1, { 0 }, 0 }

/* root_path must be a cgroup-v2 directory delegated to this process. */
gs_resource_status_t gs_resource_group_create(const char *root_path,
                                               const char *name,
                                               gs_resource_group_t *group);
gs_resource_status_t gs_resource_group_set_limits(gs_resource_group_t *group,
                                                   const gs_resource_limits_t *limits);
gs_resource_status_t gs_resource_group_attach(gs_resource_group_t *group,
                                               pid_t process_id);
/* Kill every process in this cgroup using cgroup.kill (Linux 5.14+).
 * Returns UNSUPPORTED when the kernel/controller does not expose the file. */
gs_resource_status_t gs_resource_group_kill(gs_resource_group_t *group);
gs_resource_status_t gs_resource_group_get_stats(gs_resource_group_t *group,
                                                  gs_resource_stats_t *stats);
/* Wait until cgroup.events reports populated 0. timeout_ms=0 checks once. */
gs_resource_status_t gs_resource_group_wait_empty(gs_resource_group_t *group,
                                                    unsigned int timeout_ms);
/* Fails while the cgroup is populated or otherwise cannot be removed. */
gs_resource_status_t gs_resource_group_destroy(gs_resource_group_t *group);
const char *gs_resource_status_string(gs_resource_status_t status);

#ifdef __cplusplus
}
#endif
#endif

#ifndef GRIFO_SANDBOX_DEPENDENCY_H
#define GRIFO_SANDBOX_DEPENDENCY_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum gs_dependency_status {
    GS_DEP_READY = 0,
    GS_DEP_MISSING,
    GS_DEP_INCOMPATIBLE,
    GS_DEP_NEEDS_ACTION,
    GS_DEP_UNKNOWN
} gs_dependency_status_t;

typedef enum gs_dependency_category {
    GS_DEP_INTERNAL = 0,
    GS_DEP_HOST,
    GS_DEP_OPTIONAL
} gs_dependency_category_t;

typedef enum gs_dependency_evidence_state {
    GS_DEP_EVIDENCE_DECLARED = 0,
    GS_DEP_EVIDENCE_CONFIRMED,
    GS_DEP_EVIDENCE_INFERRED,
    GS_DEP_EVIDENCE_UNVERIFIED,
    GS_DEP_EVIDENCE_CONTRADICTED
} gs_dependency_evidence_state_t;

typedef struct gs_dependency_manager {
    void *database;
} gs_dependency_manager_t;

typedef struct gs_dependency_scan_result {
    gs_dependency_status_t status;
    size_t discovered_count;
    size_t interpreter_count;
} gs_dependency_scan_result_t;

/* Open or create the dependency catalog. The parent directory must exist. */
int gs_dependency_manager_open(gs_dependency_manager_t *manager,
                               const char *database_path);

/* Close the catalog connection. Safe for a zero-initialized manager. */
void gs_dependency_manager_close(gs_dependency_manager_t *manager);

/*
 * Register a declared requirement.
 * consumer_kind: DISTRIBUTION, PROGRAM, ENVIRONMENT, HOST or FEATURE.
 * category: INTERNAL, HOST or OPTIONAL.
 * required: nonzero for a mandatory requirement.
 */
int gs_dependency_add_requirement(gs_dependency_manager_t *manager,
                                  const char *consumer_kind,
                                  const char *consumer_id,
                                  const char *name,
                                  const char *version_constraint,
                                  const char *category,
                                  int required);

/*
 * Inspect an ELF64 little-endian x86_64 file without executing or loading it.
 * Records PT_INTERP and DT_NEEDED discoveries as evidence.
 * This initial scanner does not resolve the dynamic loader's complete search
 * algorithm or symbol-version requirements; its result is therefore UNKNOWN.
 */
int gs_dependency_scan_elf(gs_dependency_manager_t *manager,
                           const char *program_path,
                           const char *consumer_kind,
                           const char *consumer_id,
                           gs_dependency_scan_result_t *result);

/* Count evidence records; useful for diagnostics and tests. */
int gs_dependency_evidence_count(gs_dependency_manager_t *manager,
                                 int64_t *count);

/* Stable human-readable status string. */
const char *gs_dependency_status_string(gs_dependency_status_t status);

#ifdef __cplusplus
}
#endif

#endif

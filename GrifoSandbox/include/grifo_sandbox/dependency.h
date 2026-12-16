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


typedef struct gs_dependency_compatibility_result {
    gs_dependency_status_t status;
    size_t checked_count;
    size_t present_count;
    size_t missing_count;
    size_t unresolved_count;
} gs_dependency_compatibility_result_t;

/*
 * Conservatively check mandatory HOST requirements for a previously scanned
 * consumer against the current host. Absolute paths (including PT_INTERP)
 * are checked exactly. SONAMEs are probed in common x86_64 library directories.
 * This is a presence probe only: it does not prove loader search-order,
 * symbol-version, libc, or ABI compatibility, and therefore never returns READY.
 * The check and its item results are persisted in the catalog.
 */
int gs_dependency_check_host(gs_dependency_manager_t *manager,
                             const char *consumer_kind,
                             const char *consumer_id,
                             const char *program_path,
                             gs_dependency_compatibility_result_t *result);

typedef struct gs_dependency_library_resolution_result {
    gs_dependency_status_t status;
    size_t checked_count;
    size_t resolved_count;
    size_t unresolved_count;
    size_t incompatible_count;
} gs_dependency_library_resolution_result_t;

/*
 * Resolve direct HOST SONAME requirements for a consumer.
 * The resolver probes standard x86_64 directories plus caller-supplied
 * absolute directories. A candidate must be a regular ELF64 little-endian
 * x86_64 ET_DYN file. It does not inspect loader cache/search order,
 * RPATH/RUNPATH, symbol versions, ABI compatibility, or transitive needs.
 * Even if every direct library is found, status remains UNKNOWN and must
 * never be used as permission to execute.
 */
int gs_dependency_resolve_libraries(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *program_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_library_resolution_result_t *result);

typedef struct gs_dependency_tree_result {
    int64_t graph_id;
    gs_dependency_status_t status;
    size_t node_count;
    size_t edge_count;
    size_t unresolved_count;
    size_t incompatible_count;
    size_t cycle_count;
    size_t max_depth;
} gs_dependency_tree_result_t;

/*
 * Build and persist a bounded direct/transitive dependency graph for an ELF
 * root. Only absolute caller-supplied search directories are accepted.
 * The scanner never executes or loads inspected files. This initial tree
 * follows DT_NEEDED only; loader search semantics, ABI and symbol versions
 * remain unverified, so the graph status never becomes READY.
 */
int gs_dependency_build_tree(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *root_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_tree_result_t *result);

/* Read persisted node and edge counts for a dependency graph. */
int gs_dependency_tree_get_counts(gs_dependency_manager_t *manager,
                                  int64_t graph_id,
                                  int64_t *node_count,
                                  int64_t *edge_count);

/* Count evidence records; useful for diagnostics and tests. */
int gs_dependency_evidence_count(gs_dependency_manager_t *manager,
                                 int64_t *count);

/* Stable human-readable status string. */
const char *gs_dependency_status_string(gs_dependency_status_t status);

#ifdef __cplusplus
}
#endif

#endif

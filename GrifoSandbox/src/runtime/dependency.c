#define _POSIX_C_SOURCE 200809L

#include "grifo_sandbox/dependency.h"

#include <elf.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <sqlite3.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

#define GS_DEP_MAX_FILE_SIZE (512ULL * 1024ULL * 1024ULL)
#define GS_DEP_MAX_PHDRS 4096U
#define GS_DEP_MAX_DYNAMIC_SIZE (16U * 1024U * 1024U)
#define GS_DEP_MAX_NEEDED 4096U
#define GS_DEP_MAX_STRING 4096U

static int gs_dep_read_at(int fd, void *buffer, size_t size, uint64_t offset)
{
    size_t done = 0;

    if (offset > (uint64_t)INT64_MAX ||
        size > (uint64_t)INT64_MAX - offset) {
        return -1;
    }

    while (done < size) {
        ssize_t amount = pread(fd, (char *)buffer + done, size - done,
                               (off_t)(offset + done));
        if (amount < 0 && errno == EINTR) {
            continue;
        }
        if (amount <= 0) {
            return -1;
        }
        done += (size_t)amount;
    }
    return 0;
}

static int gs_dep_range_valid(uint64_t offset, uint64_t length,
                              uint64_t file_size)
{
    return offset <= file_size && length <= file_size - offset;
}

static int gs_dep_exec_sql(sqlite3 *db, const char *sql)
{
    char *error = NULL;
    int rc = sqlite3_exec(db, sql, NULL, NULL, &error);
    sqlite3_free(error);
    return rc == SQLITE_OK ? 0 : -1;
}

static const char *gs_dep_schema =
    "PRAGMA foreign_keys=ON;"
    "CREATE TABLE IF NOT EXISTS dependencies ("
    " id INTEGER PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,"
    " UNIQUE(name, category));"
    "CREATE TABLE IF NOT EXISTS dependency_versions ("
    " id INTEGER PRIMARY KEY, dependency_id INTEGER NOT NULL REFERENCES dependencies(id),"
    " version TEXT, architecture TEXT, platform TEXT, compatibility TEXT);"
    "CREATE TABLE IF NOT EXISTS dependency_sources ("
    " id INTEGER PRIMARY KEY, source_key TEXT NOT NULL UNIQUE,"
    " source_type TEXT NOT NULL, method_version TEXT);"
    "CREATE TABLE IF NOT EXISTS dependency_requirements ("
    " id INTEGER PRIMARY KEY, consumer_kind TEXT NOT NULL, consumer_id TEXT NOT NULL,"
    " dependency_id INTEGER NOT NULL REFERENCES dependencies(id),"
    " version_constraint TEXT, required INTEGER NOT NULL CHECK(required IN (0,1)),"
    " feature TEXT NOT NULL DEFAULT '', source_id INTEGER REFERENCES dependency_sources(id),"
    " UNIQUE(consumer_kind, consumer_id, dependency_id, feature));"
    "CREATE TABLE IF NOT EXISTS dependency_evidence ("
    " id INTEGER PRIMARY KEY, dependency_id INTEGER NOT NULL REFERENCES dependencies(id),"
    " source_id INTEGER NOT NULL REFERENCES dependency_sources(id),"
    " evidence_state TEXT NOT NULL, detail TEXT NOT NULL, artifact_path TEXT,"
    " created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));"
    "CREATE TABLE IF NOT EXISTS dependency_checks ("
    " id INTEGER PRIMARY KEY, consumer_kind TEXT NOT NULL, consumer_id TEXT NOT NULL,"
    " program_path TEXT NOT NULL, status TEXT NOT NULL,"
    " created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));"
    "CREATE TABLE IF NOT EXISTS dependency_check_items ("
    " id INTEGER PRIMARY KEY, check_id INTEGER NOT NULL REFERENCES dependency_checks(id),"
    " dependency_id INTEGER REFERENCES dependencies(id), status TEXT NOT NULL,"
    " detail TEXT NOT NULL);"
    "CREATE TABLE IF NOT EXISTS dependency_providers ("
    " id INTEGER PRIMARY KEY, provider_key TEXT NOT NULL UNIQUE,"
    " provider_type TEXT NOT NULL, available INTEGER NOT NULL DEFAULT 0);"
    "CREATE TABLE IF NOT EXISTS dependency_resolutions ("
    " id INTEGER PRIMARY KEY, check_id INTEGER REFERENCES dependency_checks(id),"
    " provider_id INTEGER REFERENCES dependency_providers(id), action TEXT NOT NULL,"
    " authorization_state TEXT NOT NULL, attempt_state TEXT NOT NULL,"
    " verification_state TEXT NOT NULL, detail TEXT);"
    "CREATE INDEX IF NOT EXISTS idx_dep_requirements_consumer"
    " ON dependency_requirements(consumer_kind, consumer_id);"
    "CREATE INDEX IF NOT EXISTS idx_dep_evidence_dependency"
    " ON dependency_evidence(dependency_id);"
    "CREATE TABLE IF NOT EXISTS dependency_graphs ("
    " id INTEGER PRIMARY KEY, consumer_kind TEXT NOT NULL,"
    " consumer_id TEXT NOT NULL, root_path TEXT NOT NULL,"
    " status TEXT NOT NULL, created_at TEXT NOT NULL"
    " DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));"
    "CREATE TABLE IF NOT EXISTS dependency_graph_nodes ("
    " id INTEGER PRIMARY KEY, graph_id INTEGER NOT NULL"
    " REFERENCES dependency_graphs(id) ON DELETE CASCADE,"
    " path TEXT NOT NULL, soname TEXT, depth INTEGER NOT NULL,"
    " state TEXT NOT NULL, UNIQUE(graph_id,path));"
    "CREATE TABLE IF NOT EXISTS dependency_graph_edges ("
    " id INTEGER PRIMARY KEY, graph_id INTEGER NOT NULL"
    " REFERENCES dependency_graphs(id) ON DELETE CASCADE,"
    " parent_node_id INTEGER NOT NULL REFERENCES dependency_graph_nodes(id),"
    " dependency_name TEXT NOT NULL, child_node_id INTEGER"
    " REFERENCES dependency_graph_nodes(id), state TEXT NOT NULL, detail TEXT NOT NULL);"
    "CREATE INDEX IF NOT EXISTS idx_dep_graph_nodes_graph"
    " ON dependency_graph_nodes(graph_id,depth);"
    "CREATE INDEX IF NOT EXISTS idx_dep_graph_edges_graph"
    " ON dependency_graph_edges(graph_id);"
        "CREATE TABLE IF NOT EXISTS dependency_graph_search_paths ("
    " id INTEGER PRIMARY KEY, graph_id INTEGER NOT NULL REFERENCES dependency_graphs(id) ON DELETE CASCADE,"
    " node_id INTEGER NOT NULL REFERENCES dependency_graph_nodes(id),"
    " tag TEXT NOT NULL, raw_path TEXT NOT NULL, expanded_path TEXT, state TEXT NOT NULL);"
    "CREATE INDEX IF NOT EXISTS idx_dep_graph_search_paths_node ON dependency_graph_search_paths(graph_id,node_id);"
    "PRAGMA user_version=3;";

static int gs_dep_get_source(sqlite3 *db, const char *key,
                             const char *type, int64_t *source_id)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(
        db, "INSERT OR IGNORE INTO dependency_sources(source_key,source_type,method_version)"
            " VALUES(?1,?2,'1');", -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, key, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, type, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    if (rc != SQLITE_DONE) {
        return -1;
    }

    stmt = NULL;
    rc = sqlite3_prepare_v2(db,
        "SELECT id FROM dependency_sources WHERE source_key=?1;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, key, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *source_id = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

static int gs_dep_get_dependency(sqlite3 *db, const char *name,
                                 const char *category, int64_t *dependency_id)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(db,
        "INSERT OR IGNORE INTO dependencies(name,category) VALUES(?1,?2);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, name, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, category, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    if (rc != SQLITE_DONE) {
        return -1;
    }

    stmt = NULL;
    rc = sqlite3_prepare_v2(db,
        "SELECT id FROM dependencies WHERE name=?1 AND category=?2;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, name, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, category, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *dependency_id = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

static int gs_dep_record_evidence(sqlite3 *db, int64_t dependency_id,
                                  int64_t source_id, const char *state,
                                  const char *detail, const char *path)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_evidence"
        "(dependency_id,source_id,evidence_state,detail,artifact_path)"
        " VALUES(?1,?2,?3,?4,?5);", -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, dependency_id);
    sqlite3_bind_int64(stmt, 2, source_id);
    sqlite3_bind_text(stmt, 3, state, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 4, detail, -1, SQLITE_TRANSIENT);
    if (path != NULL) {
        sqlite3_bind_text(stmt, 5, path, -1, SQLITE_TRANSIENT);
    } else {
        sqlite3_bind_null(stmt, 5);
    }
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

static int gs_dep_record_requirement(sqlite3 *db, const char *consumer_kind,
                                     const char *consumer_id,
                                     int64_t dependency_id,
                                     int64_t source_id)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(db,
        "INSERT OR IGNORE INTO dependency_requirements"
        "(consumer_kind,consumer_id,dependency_id,version_constraint,required,feature,source_id)"
        " VALUES(?1,?2,?3,NULL,1,'',?4);", -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 3, dependency_id);
    sqlite3_bind_int64(stmt, 4, source_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

static int gs_dep_record_discovery(sqlite3 *db, const char *name,
                                   const char *consumer_kind,
                                   const char *consumer_id,
                                   const char *detail, const char *path)
{
    int64_t source_id = 0;
    int64_t dependency_id = 0;

    if (gs_dep_get_source(db, "elf-scanner", "SCANNER", &source_id) != 0 ||
        gs_dep_get_dependency(db, name, "HOST", &dependency_id) != 0 ||
        gs_dep_record_evidence(db, dependency_id, source_id, "INFERRED",
                               detail, path) != 0 ||
        gs_dep_record_requirement(db, consumer_kind, consumer_id,
                                  dependency_id, source_id) != 0) {
        return -1;
    }
    return 0;
}

int gs_dependency_manager_open(gs_dependency_manager_t *manager,
                               const char *database_path)
{
    sqlite3 *db = NULL;

    if (manager == NULL || database_path == NULL || database_path[0] == '\0') {
        return -1;
    }
    manager->database = NULL;
    if (sqlite3_open_v2(database_path, &db,
                        SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE |
                        SQLITE_OPEN_FULLMUTEX, NULL) != SQLITE_OK) {
        if (db != NULL) {
            sqlite3_close(db);
        }
        return -1;
    }
    sqlite3_busy_timeout(db, 3000);
    if (gs_dep_exec_sql(db, gs_dep_schema) != 0) {
        sqlite3_close(db);
        return -1;
    }
    manager->database = db;
    return 0;
}

void gs_dependency_manager_close(gs_dependency_manager_t *manager)
{
    if (manager == NULL) {
        return;
    }
    if (manager->database != NULL) {
        sqlite3_close((sqlite3 *)manager->database);
        manager->database = NULL;
    }
}

int gs_dependency_add_requirement(gs_dependency_manager_t *manager,
                                  const char *consumer_kind,
                                  const char *consumer_id,
                                  const char *name,
                                  const char *version_constraint,
                                  const char *category,
                                  int required)
{
    sqlite3 *db;
    sqlite3_stmt *stmt = NULL;
    int64_t dependency_id = 0;
    int64_t source_id = 0;
    int rc = -1;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        name == NULL || name[0] == '\0' ||
        category == NULL ||
        (strcmp(category, "INTERNAL") != 0 &&
         strcmp(category, "HOST") != 0 &&
         strcmp(category, "OPTIONAL") != 0)) {
        return -1;
    }

    db = (sqlite3 *)manager->database;
    if (gs_dep_exec_sql(db, "BEGIN IMMEDIATE;") != 0) {
        return -1;
    }
    if (gs_dep_get_dependency(db, name, category, &dependency_id) != 0 ||
        gs_dep_get_source(db, "client-declaration", "DECLARATION", &source_id) != 0) {
        goto rollback;
    }

    rc = sqlite3_prepare_v2(db,
        "INSERT OR IGNORE INTO dependency_requirements"
        "(consumer_kind,consumer_id,dependency_id,version_constraint,required,feature,source_id)"
        " VALUES(?1,?2,?3,?4,?5,'',?6);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        goto rollback;
    }
    sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 3, dependency_id);
    if (version_constraint != NULL) {
        sqlite3_bind_text(stmt, 4, version_constraint, -1, SQLITE_TRANSIENT);
    } else {
        sqlite3_bind_null(stmt, 4);
    }
    sqlite3_bind_int(stmt, 5, required != 0);
    sqlite3_bind_int64(stmt, 6, source_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    stmt = NULL;
    if (rc != SQLITE_DONE) {
        goto rollback;
    }

    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_requirements SET version_constraint=?1,"
        " required=?2,source_id=?3 WHERE consumer_kind=?4 AND consumer_id=?5"
        " AND dependency_id=?6 AND feature='';",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        goto rollback;
    }
    if (version_constraint != NULL) {
        sqlite3_bind_text(stmt, 1, version_constraint, -1, SQLITE_TRANSIENT);
    } else {
        sqlite3_bind_null(stmt, 1);
    }
    sqlite3_bind_int(stmt, 2, required != 0);
    sqlite3_bind_int64(stmt, 3, source_id);
    sqlite3_bind_text(stmt, 4, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 5, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 6, dependency_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    stmt = NULL;
    if (rc != SQLITE_DONE ||
        gs_dep_record_evidence(db, dependency_id, source_id, "DECLARED",
                               "Requirement supplied by caller", NULL) != 0 ||
        gs_dep_exec_sql(db, "COMMIT;") != 0) {
        goto rollback;
    }
    return 0;

rollback:
    if (stmt != NULL) {
        sqlite3_finalize(stmt);
    }
    (void)gs_dep_exec_sql(db, "ROLLBACK;");
    return -1;
}

static int gs_dep_vaddr_to_offset(const Elf64_Phdr *phdrs, size_t phnum,
                                  uint64_t address, uint64_t length,
                                  uint64_t file_size, uint64_t *offset)
{
    size_t i;
    for (i = 0; i < phnum; ++i) {
        uint64_t start;
        uint64_t end;
        if (phdrs[i].p_type != PT_LOAD) {
            continue;
        }
        start = phdrs[i].p_vaddr;
        if (phdrs[i].p_memsz > UINT64_MAX - start) {
            continue;
        }
        end = start + phdrs[i].p_memsz;
        if (address >= start && address <= end &&
            length <= end - address) {
            uint64_t delta = address - start;
            if (delta > phdrs[i].p_filesz ||
                length > phdrs[i].p_filesz - delta ||
                phdrs[i].p_offset > UINT64_MAX - delta) {
                continue;
            }
            *offset = phdrs[i].p_offset + delta;
            return gs_dep_range_valid(*offset, length, file_size) ? 0 : -1;
        }
    }
    return -1;
}

static int gs_dep_valid_string(const char *table, size_t table_size,
                               uint64_t index, char *out, size_t out_size)
{
    const char *start;
    const char *end;
    size_t length;

    if (index >= table_size || out_size == 0) {
        return -1;
    }
    start = table + index;
    end = memchr(start, '\0', table_size - (size_t)index);
    if (end == NULL) {
        return -1;
    }
    length = (size_t)(end - start);
    if (length == 0 || length >= out_size || length > GS_DEP_MAX_STRING) {
        return -1;
    }
    memcpy(out, start, length);
    out[length] = '\0';
    return 0;
}

int gs_dependency_scan_elf(gs_dependency_manager_t *manager,
                           const char *program_path,
                           const char *consumer_kind,
                           const char *consumer_id,
                           gs_dependency_scan_result_t *result)
{
    int fd = -1;
    struct stat st;
    Elf64_Ehdr ehdr;
    Elf64_Phdr *phdrs = NULL;
    size_t phnum;
    size_t i;
    uint64_t file_size;
    uint64_t dynamic_offset = 0;
    uint64_t dynamic_size = 0;
    uint64_t strtab_address = 0;
    uint64_t strtab_size = 0;
    uint64_t strtab_offset = 0;
    uint64_t needed[GS_DEP_MAX_NEEDED];
    size_t needed_count = 0;
    char interpreter[GS_DEP_MAX_STRING + 1];
    int has_interpreter = 0;
    int has_dynamic = 0;
    int dynamic_terminated = 0;
    unsigned char *dynamic_data = NULL;
    char *string_table = NULL;
    int status = -1;
    sqlite3 *db;

    if (manager == NULL || manager->database == NULL ||
        program_path == NULL || program_path[0] == '\0' ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        result == NULL) {
        return -1;
    }
    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;

    fd = open(program_path, O_RDONLY | O_CLOEXEC);
    if (fd < 0 || fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) ||
        st.st_size < (off_t)sizeof(ehdr) ||
        (uint64_t)st.st_size > GS_DEP_MAX_FILE_SIZE) {
        goto done;
    }
    file_size = (uint64_t)st.st_size;
    if (gs_dep_read_at(fd, &ehdr, sizeof(ehdr), 0) != 0 ||
        memcmp(ehdr.e_ident, ELFMAG, SELFMAG) != 0 ||
        ehdr.e_ident[EI_CLASS] != ELFCLASS64 ||
        ehdr.e_ident[EI_DATA] != ELFDATA2LSB ||
        ehdr.e_ident[EI_VERSION] != EV_CURRENT ||
        ehdr.e_machine != EM_X86_64 ||
        (ehdr.e_type != ET_EXEC && ehdr.e_type != ET_DYN) ||
        ehdr.e_version != EV_CURRENT ||
        ehdr.e_ehsize != sizeof(Elf64_Ehdr) ||
        ehdr.e_phentsize != sizeof(Elf64_Phdr) ||
        ehdr.e_phnum == 0 || ehdr.e_phnum > GS_DEP_MAX_PHDRS) {
        goto done;
    }
    phnum = ehdr.e_phnum;
    if (!gs_dep_range_valid(ehdr.e_phoff,
                            (uint64_t)phnum * sizeof(Elf64_Phdr), file_size)) {
        goto done;
    }
    phdrs = calloc(phnum, sizeof(*phdrs));
    if (phdrs == NULL ||
        gs_dep_read_at(fd, phdrs, phnum * sizeof(*phdrs), ehdr.e_phoff) != 0) {
        goto done;
    }

    for (i = 0; i < phnum; ++i) {
        if (!gs_dep_range_valid(phdrs[i].p_offset, phdrs[i].p_filesz, file_size)) {
            goto done;
        }
        if (phdrs[i].p_type == PT_INTERP) {
            size_t length;
            if (phdrs[i].p_filesz == 0 ||
                phdrs[i].p_filesz > sizeof(interpreter) ||
                gs_dep_read_at(fd, interpreter, (size_t)phdrs[i].p_filesz,
                              phdrs[i].p_offset) != 0) {
                goto done;
            }
            length = strnlen(interpreter, (size_t)phdrs[i].p_filesz);
            if (length == 0 || length >= sizeof(interpreter) ||
                length + 1 != phdrs[i].p_filesz) {
                goto done;
            }
            has_interpreter = 1;
        } else if (phdrs[i].p_type == PT_DYNAMIC) {
            if (has_dynamic || phdrs[i].p_filesz > GS_DEP_MAX_DYNAMIC_SIZE ||
                phdrs[i].p_filesz % sizeof(Elf64_Dyn) != 0) {
                goto done;
            }
            dynamic_offset = phdrs[i].p_offset;
            dynamic_size = phdrs[i].p_filesz;
            has_dynamic = 1;
        }
    }

    if (dynamic_size != 0) {
        size_t entries = (size_t)(dynamic_size / sizeof(Elf64_Dyn));
        size_t j;
        dynamic_data = malloc((size_t)dynamic_size);
        if (dynamic_data == NULL ||
            gs_dep_read_at(fd, dynamic_data, (size_t)dynamic_size,
                           dynamic_offset) != 0) {
            goto done;
        }
        for (j = 0; j < entries; ++j) {
            Elf64_Dyn item;
            memcpy(&item, dynamic_data + j * sizeof(item), sizeof(item));
            if (item.d_tag == DT_NULL) {
                dynamic_terminated = 1;
                break;
            }
            if (item.d_tag == DT_STRTAB) {
                strtab_address = item.d_un.d_ptr;
            } else if (item.d_tag == DT_STRSZ) {
                strtab_size = item.d_un.d_val;
            } else if (item.d_tag == DT_NEEDED) {
                if (needed_count >= GS_DEP_MAX_NEEDED) {
                    goto done;
                }
                needed[needed_count++] = item.d_un.d_val;
            }
        }
        if (!dynamic_terminated) {
            goto done;
        }
        if (needed_count > 0) {
            if (strtab_address == 0 || strtab_size == 0 ||
                strtab_size > GS_DEP_MAX_DYNAMIC_SIZE ||
                gs_dep_vaddr_to_offset(phdrs, phnum, strtab_address,
                                       strtab_size, file_size,
                                       &strtab_offset) != 0) {
                goto done;
            }
            string_table = malloc((size_t)strtab_size);
            if (string_table == NULL ||
                gs_dep_read_at(fd, string_table, (size_t)strtab_size,
                               strtab_offset) != 0) {
                goto done;
            }
        }
    }

    if (gs_dep_exec_sql(db, "BEGIN IMMEDIATE;") != 0) {
        goto done;
    }
    {
        sqlite3_stmt *stmt = NULL;
        int rc = sqlite3_prepare_v2(db,
            "INSERT INTO dependency_checks"
            "(consumer_kind,consumer_id,program_path,status)"
            " VALUES(?1,?2,?3,'UNKNOWN');", -1, &stmt, NULL);
        if (rc != SQLITE_OK) {
            (void)gs_dep_exec_sql(db, "ROLLBACK;");
            goto done;
        }
        sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
        sqlite3_bind_text(stmt, 3, program_path, -1, SQLITE_TRANSIENT);
        rc = sqlite3_step(stmt);
        sqlite3_finalize(stmt);
        if (rc != SQLITE_DONE) {
            (void)gs_dep_exec_sql(db, "ROLLBACK;");
            goto done;
        }
    }

    if (has_interpreter) {
        if (gs_dep_record_discovery(db, interpreter, consumer_kind, consumer_id,
                                    "ELF PT_INTERP interpreter declaration",
                                    program_path) != 0) {
            (void)gs_dep_exec_sql(db, "ROLLBACK;");
            goto done;
        }
        result->interpreter_count = 1;
        result->discovered_count++;
    }
    for (i = 0; i < needed_count; ++i) {
        char name[GS_DEP_MAX_STRING + 1];
        if (gs_dep_valid_string(string_table, (size_t)strtab_size,
                                needed[i], name, sizeof(name)) != 0 ||
            gs_dep_record_discovery(db, name, consumer_kind, consumer_id,
                                    "ELF DT_NEEDED entry", program_path) != 0) {
            (void)gs_dep_exec_sql(db, "ROLLBACK;");
            goto done;
        }
        result->discovered_count++;
    }
    if (gs_dep_exec_sql(db, "COMMIT;") != 0) {
        (void)gs_dep_exec_sql(db, "ROLLBACK;");
        goto done;
    }
    result->status = GS_DEP_UNKNOWN;
    status = 0;

done:
    if (fd >= 0) {
        close(fd);
    }
    free(phdrs);
    free(dynamic_data);
    free(string_table);
    return status;
}


static int gs_dep_host_file_exists(const char *name)
{
    static const char *directories[] = {
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/lib",
        "/usr/lib",
        "/usr/local/lib"
    };
    struct stat st;
    size_t i;
    char candidate[PATH_MAX];

    if (name == NULL || name[0] == '\0') {
        return 0;
    }
    if (name[0] == '/') {
        return stat(name, &st) == 0 && S_ISREG(st.st_mode);
    }
    if (strchr(name, '/') != NULL) {
        return 0;
    }
    for (i = 0; i < sizeof(directories) / sizeof(directories[0]); ++i) {
        int length = snprintf(candidate, sizeof(candidate), "%s/%s",
                              directories[i], name);
        if (length < 0 || (size_t)length >= sizeof(candidate)) {
            continue;
        }
        if (stat(candidate, &st) == 0 && S_ISREG(st.st_mode)) {
            return 1;
        }
    }
    return 0;
}

int gs_dependency_check_host(gs_dependency_manager_t *manager,
                             const char *consumer_kind,
                             const char *consumer_id,
                             const char *program_path,
                             gs_dependency_compatibility_result_t *result)
{
    sqlite3 *db;
    sqlite3_stmt *query = NULL;
    sqlite3_stmt *check_insert = NULL;
    sqlite3_stmt *item_insert = NULL;
    sqlite3_int64 check_id;
    int rc;
    int absolute_missing = 0;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        program_path == NULL || program_path[0] == '\0' ||
        result == NULL) {
        return -1;
    }
    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;

    if (gs_dep_exec_sql(db, "BEGIN IMMEDIATE;") != 0) {
        return -1;
    }
    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_checks"
        "(consumer_kind,consumer_id,program_path,status)"
        " VALUES(?1,?2,?3,'UNKNOWN');",
        -1, &check_insert, NULL);
    if (rc != SQLITE_OK) {
        goto fail;
    }
    sqlite3_bind_text(check_insert, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(check_insert, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(check_insert, 3, program_path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(check_insert);
    sqlite3_finalize(check_insert);
    check_insert = NULL;
    if (rc != SQLITE_DONE) {
        goto fail;
    }
    check_id = sqlite3_last_insert_rowid(db);

    rc = sqlite3_prepare_v2(db,
        "SELECT d.name FROM dependency_requirements r"
        " JOIN dependencies d ON d.id=r.dependency_id"
        " WHERE r.consumer_kind=?1 AND r.consumer_id=?2"
        " AND d.category='HOST' AND r.required=1 ORDER BY d.name;",
        -1, &query, NULL);
    if (rc != SQLITE_OK) {
        goto fail;
    }
    sqlite3_bind_text(query, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(query, 2, consumer_id, -1, SQLITE_TRANSIENT);

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_check_items(check_id,dependency_id,status,detail)"
        " SELECT ?1,d.id,?2,?3 FROM dependencies d WHERE d.name=?4 AND d.category='HOST';",
        -1, &item_insert, NULL);
    if (rc != SQLITE_OK) {
        goto fail;
    }

    while ((rc = sqlite3_step(query)) == SQLITE_ROW) {
        const unsigned char *raw_name = sqlite3_column_text(query, 0);
        const char *name = raw_name != NULL ? (const char *)raw_name : "";
        int present = gs_dep_host_file_exists(name);
        const char *item_status;
        const char *detail;

        result->checked_count++;
        if (present) {
            result->present_count++;
            item_status = "PRESENT";
            detail = "A regular file with this name was found in the host probe paths; ABI remains unverified.";
        } else if (name[0] == '/') {
            result->missing_count++;
            absolute_missing = 1;
            item_status = "MISSING";
            detail = "The exact absolute host path does not exist or is not a regular file.";
        } else {
            result->unresolved_count++;
            item_status = "UNKNOWN";
            detail = "Not found in the limited standard search paths; loader search paths and caches were not resolved.";
        }

        sqlite3_reset(item_insert);
        sqlite3_clear_bindings(item_insert);
        sqlite3_bind_int64(item_insert, 1, check_id);
        sqlite3_bind_text(item_insert, 2, item_status, -1, SQLITE_STATIC);
        sqlite3_bind_text(item_insert, 3, detail, -1, SQLITE_STATIC);
        sqlite3_bind_text(item_insert, 4, name, -1, SQLITE_TRANSIENT);
        if (sqlite3_step(item_insert) != SQLITE_DONE) {
            goto fail;
        }
    }
    if (rc != SQLITE_DONE) {
        goto fail;
    }
    sqlite3_finalize(query);
    query = NULL;
    sqlite3_finalize(item_insert);
    item_insert = NULL;

    result->status = absolute_missing ? GS_DEP_MISSING : GS_DEP_UNKNOWN;
    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_checks SET status=?1 WHERE id=?2;",
        -1, &check_insert, NULL);
    if (rc != SQLITE_OK) {
        goto fail;
    }
    sqlite3_bind_text(check_insert, 1,
                      gs_dependency_status_string(result->status),
                      -1, SQLITE_STATIC);
    sqlite3_bind_int64(check_insert, 2, check_id);
    rc = sqlite3_step(check_insert);
    sqlite3_finalize(check_insert);
    check_insert = NULL;
    if (rc != SQLITE_DONE || gs_dep_exec_sql(db, "COMMIT;") != 0) {
        goto fail;
    }
    return 0;

fail:
    if (query != NULL) {
        sqlite3_finalize(query);
    }
    if (check_insert != NULL) {
        sqlite3_finalize(check_insert);
    }
    if (item_insert != NULL) {
        sqlite3_finalize(item_insert);
    }
    (void)gs_dep_exec_sql(db, "ROLLBACK;");
    return -1;
}



#define GS_DEP_MAX_EXTRA_SEARCH_PATHS 128U

static int gs_dep_validate_library_file(const char *path)
{
    int fd;
    Elf64_Ehdr header;
    struct stat st;
    int valid = 0;

    fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) {
        return 0;
    }
    if (fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) ||
        st.st_size < (off_t)sizeof(header) ||
        gs_dep_read_at(fd, &header, sizeof(header), 0) != 0) {
        close(fd);
        return 0;
    }
    if (memcmp(header.e_ident, ELFMAG, SELFMAG) == 0 &&
        header.e_ident[EI_CLASS] == ELFCLASS64 &&
        header.e_ident[EI_DATA] == ELFDATA2LSB &&
        header.e_ident[EI_VERSION] == EV_CURRENT &&
        header.e_machine == EM_X86_64 &&
        header.e_type == ET_DYN) {
        valid = 1;
    }
    close(fd);
    return valid ? 1 : -1;
}

/* Returns 1 for a compatible ELF candidate, -1 for a wrong ELF candidate,
 * and 0 when no regular candidate was found in the directory. */
static int gs_dep_probe_library_directory(const char *directory,
                                         const char *name,
                                         char *resolved_path,
                                         size_t resolved_path_size)
{
    char candidate[PATH_MAX];
    struct stat st;
    int length;
    int validation;

    if (directory == NULL || directory[0] != '/' ||
        name == NULL || name[0] == '\0' || strchr(name, '/') != NULL) {
        return 0;
    }
    length = snprintf(candidate, sizeof(candidate), "%s/%s", directory, name);
    if (length < 0 || (size_t)length >= sizeof(candidate) ||
        stat(candidate, &st) != 0 || !S_ISREG(st.st_mode)) {
        return 0;
    }
    validation = gs_dep_validate_library_file(candidate);
    if (validation == 1 && resolved_path != NULL && resolved_path_size > 0) {
        (void)snprintf(resolved_path, resolved_path_size, "%s", candidate);
    }
    return validation;
}

int gs_dependency_resolve_libraries(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *program_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_library_resolution_result_t *result)
{
    static const char *default_paths[] = {
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/local/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/usr/local/lib64",
        "/lib",
        "/usr/lib",
        "/usr/local/lib"
    };
    sqlite3 *db;
    sqlite3_stmt *query = NULL;
    sqlite3_stmt *check_insert = NULL;
    sqlite3_stmt *item_insert = NULL;
    sqlite3_int64 check_id;
    int rc;
    size_t i;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        program_path == NULL || program_path[0] == '\0' ||
        result == NULL || search_path_count > GS_DEP_MAX_EXTRA_SEARCH_PATHS ||
        (search_path_count > 0 && search_paths == NULL)) {
        return -1;
    }
    for (i = 0; i < search_path_count; ++i) {
        if (search_paths[i] == NULL || search_paths[i][0] != '/') {
            return -1;
        }
    }

    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;
    if (gs_dep_exec_sql(db, "BEGIN IMMEDIATE;") != 0) {
        return -1;
    }

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_checks"
        "(consumer_kind,consumer_id,program_path,status)"
        " VALUES(?1,?2,?3,'UNKNOWN');",
        -1, &check_insert, NULL);
    if (rc != SQLITE_OK) {
        goto resolver_fail;
    }
    sqlite3_bind_text(check_insert, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(check_insert, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(check_insert, 3, program_path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(check_insert);
    sqlite3_finalize(check_insert);
    check_insert = NULL;
    if (rc != SQLITE_DONE) {
        goto resolver_fail;
    }
    check_id = sqlite3_last_insert_rowid(db);

    rc = sqlite3_prepare_v2(db,
        "SELECT d.id,d.name FROM dependency_requirements r"
        " JOIN dependencies d ON d.id=r.dependency_id"
        " WHERE r.consumer_kind=?1 AND r.consumer_id=?2"
        " AND d.category='HOST' AND r.required=1 ORDER BY d.name;",
        -1, &query, NULL);
    if (rc != SQLITE_OK) {
        goto resolver_fail;
    }
    sqlite3_bind_text(query, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(query, 2, consumer_id, -1, SQLITE_TRANSIENT);

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_check_items(check_id,dependency_id,status,detail)"
        " VALUES(?1,?2,?3,?4);",
        -1, &item_insert, NULL);
    if (rc != SQLITE_OK) {
        goto resolver_fail;
    }

    while ((rc = sqlite3_step(query)) == SQLITE_ROW) {
        sqlite3_int64 dependency_id = sqlite3_column_int64(query, 0);
        const unsigned char *raw_name = sqlite3_column_text(query, 1);
        const char *name = raw_name != NULL ? (const char *)raw_name : "";
        char resolved[PATH_MAX] = "";
        int found = 0;
        int incompatible = 0;
        const char *item_status;
        char detail[PATH_MAX + 160];
        size_t path_index;

        /* Absolute PT_INTERP entries are checked by gs_dependency_check_host. */
        if (name[0] == '/') {
            continue;
        }
        result->checked_count++;
        for (path_index = 0;
             path_index < sizeof(default_paths) / sizeof(default_paths[0]);
             ++path_index) {
            int probe = gs_dep_probe_library_directory(default_paths[path_index],
                                                        name, resolved,
                                                        sizeof(resolved));
            if (probe == 1) {
                found = 1;
                break;
            }
            if (probe < 0) {
                incompatible = 1;
            }
        }
        if (!found) {
            for (path_index = 0; path_index < search_path_count; ++path_index) {
                int probe = gs_dep_probe_library_directory(search_paths[path_index],
                                                            name, resolved,
                                                            sizeof(resolved));
                if (probe == 1) {
                    found = 1;
                    break;
                }
                if (probe < 0) {
                    incompatible = 1;
                }
            }
        }

        if (found) {
            result->resolved_count++;
            item_status = "RESOLVED";
            (void)snprintf(detail, sizeof(detail),
                           "Found ELF64 little-endian x86_64 ET_DYN candidate at %s; ABI and loader compatibility remain unverified.",
                           resolved);
        } else if (incompatible) {
            result->incompatible_count++;
            item_status = "INCOMPATIBLE";
            (void)snprintf(detail, sizeof(detail),
                           "A file with this SONAME was found, but it is not a valid ELF64 little-endian x86_64 shared object.");
        } else {
            result->unresolved_count++;
            item_status = "UNKNOWN";
            (void)snprintf(detail, sizeof(detail),
                           "SONAME not found in configured probe paths; loader cache, RPATH/RUNPATH and other paths were not resolved.");
        }

        sqlite3_reset(item_insert);
        sqlite3_clear_bindings(item_insert);
        sqlite3_bind_int64(item_insert, 1, check_id);
        sqlite3_bind_int64(item_insert, 2, dependency_id);
        sqlite3_bind_text(item_insert, 3, item_status, -1, SQLITE_STATIC);
        sqlite3_bind_text(item_insert, 4, detail, -1, SQLITE_TRANSIENT);
        if (sqlite3_step(item_insert) != SQLITE_DONE) {
            goto resolver_fail;
        }
    }
    if (rc != SQLITE_DONE) {
        goto resolver_fail;
    }
    sqlite3_finalize(query);
    query = NULL;
    sqlite3_finalize(item_insert);
    item_insert = NULL;

    result->status = result->incompatible_count > 0 ?
                     GS_DEP_INCOMPATIBLE : GS_DEP_UNKNOWN;
    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_checks SET status=?1 WHERE id=?2;",
        -1, &check_insert, NULL);
    if (rc != SQLITE_OK) {
        goto resolver_fail;
    }
    sqlite3_bind_text(check_insert, 1,
                      gs_dependency_status_string(result->status),
                      -1, SQLITE_STATIC);
    sqlite3_bind_int64(check_insert, 2, check_id);
    rc = sqlite3_step(check_insert);
    sqlite3_finalize(check_insert);
    check_insert = NULL;
    if (rc != SQLITE_DONE || gs_dep_exec_sql(db, "COMMIT;") != 0) {
        goto resolver_fail;
    }
    return 0;

resolver_fail:
    if (query != NULL) {
        sqlite3_finalize(query);
    }
    if (check_insert != NULL) {
        sqlite3_finalize(check_insert);
    }
    if (item_insert != NULL) {
        sqlite3_finalize(item_insert);
    }
    (void)gs_dep_exec_sql(db, "ROLLBACK;");
    return -1;
}



#define GS_DEP_TREE_MAX_NODES 4096U
#define GS_DEP_TREE_MAX_DEPTH 64U

typedef struct gs_dep_tree_context {
    sqlite3 *db;
    int64_t graph_id;
    char graph_key[32];
    const char *const *search_paths;
    size_t search_path_count;
    gs_dependency_tree_result_t *result;
} gs_dep_tree_context_t;

static int gs_dep_tree_evidence_cursor(sqlite3 *db, int64_t *cursor)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(db,
        "SELECT COALESCE(MAX(id),0) FROM dependency_evidence;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *cursor = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

static int gs_dep_tree_find_node(gs_dep_tree_context_t *context,
                                 const char *path,
                                 int64_t *node_id)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(context->db,
        "SELECT id FROM dependency_graph_nodes WHERE graph_id=?1 AND path=?2;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, context->graph_id);
    sqlite3_bind_text(stmt, 2, path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *node_id = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 1;
    }
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

static int gs_dep_tree_add_node(gs_dep_tree_context_t *context,
                                const char *path,
                                const char *soname,
                                size_t depth,
                                const char *state,
                                int64_t *node_id,
                                int *created)
{
    sqlite3_stmt *stmt = NULL;
    int found = gs_dep_tree_find_node(context, path, node_id);
    int rc;

    if (found < 0) {
        return -1;
    }
    if (found == 1) {
        *created = 0;
        return 0;
    }
    if (context->result->node_count >= GS_DEP_TREE_MAX_NODES) {
        return -1;
    }
    rc = sqlite3_prepare_v2(context->db,
        "INSERT INTO dependency_graph_nodes"
        "(graph_id,path,soname,depth,state) VALUES(?1,?2,?3,?4,?5);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, context->graph_id);
    sqlite3_bind_text(stmt, 2, path, -1, SQLITE_TRANSIENT);
    if (soname != NULL) {
        sqlite3_bind_text(stmt, 3, soname, -1, SQLITE_TRANSIENT);
    } else {
        sqlite3_bind_null(stmt, 3);
    }
    sqlite3_bind_int64(stmt, 4, (sqlite3_int64)depth);
    sqlite3_bind_text(stmt, 5, state, -1, SQLITE_STATIC);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    if (rc != SQLITE_DONE) {
        return -1;
    }
    *node_id = sqlite3_last_insert_rowid(context->db);
    *created = 1;
    context->result->node_count++;
    if (depth > context->result->max_depth) {
        context->result->max_depth = depth;
    }
    return 0;
}

static int gs_dep_tree_add_edge(gs_dep_tree_context_t *context,
                                int64_t parent_node_id,
                                const char *name,
                                int64_t child_node_id,
                                int has_child,
                                const char *state,
                                const char *detail)
{
    sqlite3_stmt *stmt = NULL;
    int rc = sqlite3_prepare_v2(context->db,
        "INSERT INTO dependency_graph_edges"
        "(graph_id,parent_node_id,dependency_name,child_node_id,state,detail)"
        " VALUES(?1,?2,?3,?4,?5,?6);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, context->graph_id);
    sqlite3_bind_int64(stmt, 2, parent_node_id);
    sqlite3_bind_text(stmt, 3, name, -1, SQLITE_TRANSIENT);
    if (has_child) {
        sqlite3_bind_int64(stmt, 4, child_node_id);
    } else {
        sqlite3_bind_null(stmt, 4);
    }
    sqlite3_bind_text(stmt, 5, state, -1, SQLITE_STATIC);
    sqlite3_bind_text(stmt, 6, detail, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    if (rc == SQLITE_DONE) {
        context->result->edge_count++;
        return 0;
    }
    return -1;
}

static int gs_dep_tree_expand_origin(const char *raw, const char *origin,
                                    char *expanded, size_t expanded_size)
{
    const char *cursor = raw;
    size_t used = 0, origin_length = strlen(origin);
    if (raw == NULL || origin == NULL || expanded == NULL || expanded_size == 0) return -1;
    while (*cursor != '\0') {
        size_t token_length = 0;
        if (strncmp(cursor, "\${ORIGIN}", 9) == 0) token_length = 9;
        else if (strncmp(cursor, "$ORIGIN", 7) == 0) token_length = 7;
        if (token_length != 0) {
            if (origin_length >= expanded_size - used) return -1;
            memcpy(expanded + used, origin, origin_length); used += origin_length; cursor += token_length;
        } else {
            if (*cursor == '
                                    const char *name,
                                    char *resolved,
                                    size_t resolved_size,
                                    int *incompatible)
{
    static const char *default_paths[] = {
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/local/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/usr/local/lib64",
        "/lib",
        "/usr/lib",
        "/usr/local/lib"
    };
    size_t i;
    *incompatible = 0;

    /* DT_NEEDED values containing a slash require loader token/path semantics. */
    if (name == NULL || name[0] == '\0' || strchr(name, '/') != NULL) {
        return 0;
    }
    for (i = 0; i < sizeof(default_paths) / sizeof(default_paths[0]); ++i) {
        int probe = gs_dep_probe_library_directory(default_paths[i], name,
                                                    resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    for (i = 0; i < context->search_path_count; ++i) {
        int probe = gs_dep_probe_library_directory(context->search_paths[i],
                                                    name, resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    return 0;
}


static int gs_dep_tree_visit(gs_dep_tree_context_t *context,
                             const char *path,
                             size_t depth,
                             int64_t node_id,
                             const char **ancestors,
                             size_t ancestor_count)
{
    sqlite3_stmt *query = NULL;
    gs_dependency_scan_result_t scan;
    int64_t evidence_cursor = 0;
    char **names = NULL;
    size_t name_count = 0;
    size_t i;
    int rc;
    int processing_failed;

    if (depth > GS_DEP_TREE_MAX_DEPTH ||
        gs_dep_tree_evidence_cursor(context->db, &evidence_cursor) != 0) {
        return -1;
    }
    {
        gs_dependency_manager_t manager;
        manager.database = context->db;
        if (gs_dependency_scan_elf(&manager, path, "TREE",
                                   context->graph_key, &scan) != 0) {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCAN_FAILED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc == SQLITE_OK) {
            sqlite3_bind_int64(update, 1, node_id);
            (void)sqlite3_step(update);
        }
        sqlite3_finalize(update);
            context->result->unresolved_count++;
            return 0;
        }
    }

    if (gs_dep_tree_record_search_paths(context, path, node_id) != 0) {
        context->result->unresolved_count++;
    }

    names = calloc(GS_DEP_MAX_NEEDED, sizeof(*names));
    if (names == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2(context->db,
        "SELECT DISTINCT d.name FROM dependency_evidence e"
        " JOIN dependencies d ON d.id=e.dependency_id"
        " WHERE e.id>?1 AND e.artifact_path=?2"
        " AND e.detail='ELF DT_NEEDED entry' ORDER BY d.name;",
        -1, &query, NULL);
    if (rc != SQLITE_OK) {
        free(names);
        return -1;
    }
    sqlite3_bind_int64(query, 1, evidence_cursor);
    sqlite3_bind_text(query, 2, path, -1, SQLITE_TRANSIENT);
    while ((rc = sqlite3_step(query)) == SQLITE_ROW) {
        const unsigned char *raw_name = sqlite3_column_text(query, 0);
        const char *name = raw_name != NULL ? (const char *)raw_name : "";
        if (name_count >= GS_DEP_MAX_NEEDED) {
            rc = SQLITE_TOOBIG;
            break;
        }
        names[name_count] = strdup(name);
        if (names[name_count] == NULL) {
            rc = SQLITE_NOMEM;
            break;
        }
        name_count++;
    }
    sqlite3_finalize(query);
    query = NULL;
    if (rc != SQLITE_DONE) {
        for (i = 0; i < name_count; ++i) {
            free(names[i]);
        }
        free(names);
        return -1;
    }

    for (i = 0; i < name_count; ++i) {
        const char *name = names[i];
        char resolved[PATH_MAX] = "";
        int incompatible = 0;
        int found;
        size_t ancestor_index;
        int cycle = 0;
        int64_t child_id = 0;
        int created = 0;

        found = gs_dep_tree_resolve_name(context, name, resolved,
                                         sizeof(resolved), &incompatible);
        if (found == 1) {
            if (strcmp(path, resolved) == 0) {
                cycle = 1;
            }
            for (ancestor_index = 0; ancestor_index < ancestor_count;
                 ++ancestor_index) {
                if (strcmp(ancestors[ancestor_index], resolved) == 0) {
                    cycle = 1;
                    break;
                }
            }
            if (gs_dep_tree_find_node(context, resolved, &child_id) < 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (cycle) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "CYCLE",
                                          "Dependency points to a node on the active traversal path.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                context->result->cycle_count++;
                continue;
            }
            if (child_id != 0) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "SHARED",
                                          "This library node was already visited elsewhere in the graph.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (depth >= GS_DEP_TREE_MAX_DEPTH ||
                context->result->node_count >= GS_DEP_TREE_MAX_NODES) {
                context->result->unresolved_count++;
                if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                          "LIMIT_REACHED",
                                          "Configured traversal depth or node limit reached.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (gs_dep_tree_add_node(context, resolved, name, depth + 1,
                                     "DISCOVERED", &child_id, &created) != 0 ||
                gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                     "RESOLVED",
                                     "ELF64 x86_64 ET_DYN candidate found; ABI remains unverified.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (created) {
                const char *next_ancestors[GS_DEP_TREE_MAX_DEPTH + 1];
                if (ancestor_count > GS_DEP_TREE_MAX_DEPTH) {
                    rc = SQLITE_TOOBIG;
                    break;
                }
                for (ancestor_index = 0; ancestor_index < ancestor_count;
                     ++ancestor_index) {
                    next_ancestors[ancestor_index] = ancestors[ancestor_index];
                }
                next_ancestors[ancestor_count] = path;
                if (gs_dep_tree_visit(context, resolved, depth + 1,
                                      child_id, next_ancestors,
                                      ancestor_count + 1) != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
            }
        } else if (incompatible) {
            context->result->incompatible_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "INCOMPATIBLE",
                                      "A matching filename exists but is not an ELF64 little-endian x86_64 ET_DYN object.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        } else {
            context->result->unresolved_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "UNKNOWN",
                                      "SONAME was not found in configured probe paths, or requires loader path semantics not yet implemented.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        }
    }
    processing_failed = (i < name_count);
    for (i = 0; i < name_count; ++i) {
        free(names[i]);
    }
    free(names);
    if (processing_failed) {
        return -1;
    }
    {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCANNED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc != SQLITE_OK) {
            return -1;
        }
        sqlite3_bind_int64(update, 1, node_id);
        rc = sqlite3_step(update);
        sqlite3_finalize(update);
        if (rc != SQLITE_DONE) {
            return -1;
        }
    }
    return 0;
}

int gs_dependency_build_tree(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *root_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_tree_result_t *result)
{
    sqlite3 *db;
    sqlite3_stmt *stmt = NULL;
    gs_dep_tree_context_t context;
    int64_t root_node_id = 0;
    int created = 0;
    int rc;
    size_t i;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        root_path == NULL || root_path[0] == '\0' || result == NULL ||
        search_path_count > GS_DEP_MAX_EXTRA_SEARCH_PATHS ||
        (search_path_count > 0 && search_paths == NULL)) {
        return -1;
    }
    for (i = 0; i < search_path_count; ++i) {
        if (search_paths[i] == NULL || search_paths[i][0] != '/') {
            return -1;
        }
    }
    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;
    memset(&context, 0, sizeof(context));
    context.db = db;
    context.search_paths = search_paths;
    context.search_path_count = search_path_count;
    context.result = result;

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_graphs"
        "(consumer_kind,consumer_id,root_path,status)"
        " VALUES(?1,?2,?3,'UNKNOWN');",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 3, root_path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    stmt = NULL;
    if (rc != SQLITE_DONE) {
        return -1;
    }
    context.graph_id = sqlite3_last_insert_rowid(db);
    result->graph_id = context.graph_id;
    (void)snprintf(context.graph_key, sizeof(context.graph_key), "%lld",
                   (long long)context.graph_id);

    if (gs_dep_tree_add_node(&context, root_path, NULL, 0, "ROOT",
                             &root_node_id, &created) != 0 || !created) {
        return -1;
    }
    {
        const char *ancestors[1];
        if (gs_dep_tree_visit(&context, root_path, 0, root_node_id,
                              ancestors, 0) != 0) {
            result->status = GS_DEP_UNKNOWN;
            return -1;
        }
    }
    result->status = result->incompatible_count > 0 ?
                     GS_DEP_INCOMPATIBLE : GS_DEP_UNKNOWN;
    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_graphs SET status=?1 WHERE id=?2;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, gs_dependency_status_string(result->status),
                      -1, SQLITE_STATIC);
    sqlite3_bind_int64(stmt, 2, context.graph_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

int gs_dependency_tree_get_counts(gs_dependency_manager_t *manager,
                                  int64_t graph_id,
                                  int64_t *node_count,
                                  int64_t *edge_count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;
    if (manager == NULL || manager->database == NULL || graph_id <= 0 ||
        node_count == NULL || edge_count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
        "SELECT (SELECT COUNT(*) FROM dependency_graph_nodes WHERE graph_id=?1),"
        " (SELECT COUNT(*) FROM dependency_graph_edges WHERE graph_id=?1);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, graph_id);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *node_count = sqlite3_column_int64(stmt, 0);
        *edge_count = sqlite3_column_int64(stmt, 1);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}


int gs_dependency_evidence_count(gs_dependency_manager_t *manager,
                                 int64_t *count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;

    if (manager == NULL || manager->database == NULL || count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
                            "SELECT COUNT(*) FROM dependency_evidence;",
                            -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *count = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

const char *gs_dependency_status_string(gs_dependency_status_t status)
{
    switch (status) {
    case GS_DEP_READY:
        return "READY";
    case GS_DEP_MISSING:
        return "MISSING";
    case GS_DEP_INCOMPATIBLE:
        return "INCOMPATIBLE";
    case GS_DEP_NEEDS_ACTION:
        return "NEEDS_ACTION";
    case GS_DEP_UNKNOWN:
    default:
        return "UNKNOWN";
    }
}
 || used + 1 >= expanded_size) return -1;
            expanded[used++] = *cursor++;
        }
    }
    expanded[used] = '\0';
    return used > 0 && expanded[0] == '/' ? 0 : -1;
}

/* Persist RPATH/RUNPATH metadata; only absolute paths and $ORIGIN expansions
 * become probe paths. Unsupported tokens and empty components stay recorded. */
static int gs_dep_tree_record_search_paths(gs_dep_tree_context_t *context,
                                           const char *path, int64_t node_id)
{
    int fd = -1, terminated = 0, result = -1;
    struct stat st;
    Elf64_Ehdr ehdr;
    Elf64_Phdr *phdrs = NULL;
    unsigned char *dynamic_data = NULL;
    char *strings = NULL;
    uint64_t dynamic_offset = 0, dynamic_size = 0, strtab_address = 0, strtab_size = 0, strtab_offset = 0;
    uint64_t offsets[64];
    const char *tags[64];
    size_t offset_count = 0, phnum, i;
    char origin[PATH_MAX];
    char *slash;
    sqlite3_stmt *insert = NULL;

    if (path == NULL || strlen(path) >= sizeof(origin)) return -1;
    (void)snprintf(origin, sizeof(origin), "%s", path);
    slash = strrchr(origin, '/');
    if (slash == NULL) return -1;
    if (slash == origin) slash[1] = '\0'; else *slash = '\0';
    fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0 || fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) ||
        st.st_size < (off_t)sizeof(ehdr) || (uint64_t)st.st_size > GS_DEP_MAX_FILE_SIZE ||
        gs_dep_read_at(fd, &ehdr, sizeof(ehdr), 0) != 0 ||
        memcmp(ehdr.e_ident, ELFMAG, SELFMAG) != 0 ||
        ehdr.e_ident[EI_CLASS] != ELFCLASS64 || ehdr.e_ident[EI_DATA] != ELFDATA2LSB ||
        ehdr.e_machine != EM_X86_64 || ehdr.e_phentsize != sizeof(Elf64_Phdr) ||
        ehdr.e_phnum == 0 || ehdr.e_phnum > GS_DEP_MAX_PHDRS) goto done;
    phnum = ehdr.e_phnum;
    if (!gs_dep_range_valid(ehdr.e_phoff, (uint64_t)phnum * sizeof(Elf64_Phdr), (uint64_t)st.st_size)) goto done;
    phdrs = calloc(phnum, sizeof(*phdrs));
    if (phdrs == NULL || gs_dep_read_at(fd, phdrs, phnum * sizeof(*phdrs), ehdr.e_phoff) != 0) goto done;
    for (i = 0; i < phnum; ++i) if (phdrs[i].p_type == PT_DYNAMIC) {
        if (dynamic_size != 0 || phdrs[i].p_filesz > GS_DEP_MAX_DYNAMIC_SIZE ||
            phdrs[i].p_filesz % sizeof(Elf64_Dyn) != 0) goto done;
        dynamic_offset = phdrs[i].p_offset; dynamic_size = phdrs[i].p_filesz;
    }
    if (dynamic_size == 0) { result = 0; goto done; }
    dynamic_data = malloc((size_t)dynamic_size);
    if (dynamic_data == NULL || gs_dep_read_at(fd, dynamic_data, (size_t)dynamic_size, dynamic_offset) != 0) goto done;
    for (i = 0; i < (size_t)(dynamic_size / sizeof(Elf64_Dyn)); ++i) {
        Elf64_Dyn item;
        memcpy(&item, dynamic_data + i * sizeof(item), sizeof(item));
        if (item.d_tag == DT_NULL) { terminated = 1; break; }
        if (item.d_tag == DT_STRTAB) strtab_address = item.d_un.d_ptr;
        else if (item.d_tag == DT_STRSZ) strtab_size = item.d_un.d_val;
        else if (item.d_tag == DT_RPATH || item.d_tag == DT_RUNPATH) {
            if (offset_count >= 64) goto done;
            offsets[offset_count] = item.d_un.d_val;
            tags[offset_count++] = item.d_tag == DT_RPATH ? "DT_RPATH" : "DT_RUNPATH";
        }
    }
    if (!terminated) goto done;
    if (offset_count == 0) { result = 0; goto done; }
    if (strtab_address == 0 || strtab_size == 0 || strtab_size > GS_DEP_MAX_DYNAMIC_SIZE ||
        gs_dep_vaddr_to_offset(phdrs, phnum, strtab_address, strtab_size, (uint64_t)st.st_size, &strtab_offset) != 0) goto done;
    strings = malloc((size_t)strtab_size);
    if (strings == NULL || gs_dep_read_at(fd, strings, (size_t)strtab_size, strtab_offset) != 0) goto done;
    if (sqlite3_prepare_v2(context->db,
        "INSERT INTO dependency_graph_search_paths(graph_id,node_id,tag,raw_path,expanded_path,state) VALUES(?1,?2,?3,?4,?5,?6);",
        -1, &insert, NULL) != SQLITE_OK) goto done;
    for (i = 0; i < offset_count; ++i) {
        char raw[GS_DEP_MAX_STRING + 1];
        char *part, *saveptr = NULL;
        if (gs_dep_valid_string(strings, (size_t)strtab_size, offsets[i], raw, sizeof(raw)) != 0) goto done;
        part = strtok_r(raw, ":", &saveptr);
        if (part == NULL) { part = raw; saveptr = NULL; }
        do {
            char expanded[PATH_MAX];
            int usable = 0;
            const char *state = "UNSUPPORTED";
            if (part[0] != '\0') {
                if (strstr(part, "$ORIGIN") != NULL || strstr(part, "\${ORIGIN}") != NULL)
                    usable = gs_dep_tree_expand_origin(part, origin, expanded, sizeof(expanded)) == 0;
                else if (part[0] == '/' && strchr(part, '
                                    const char *name,
                                    char *resolved,
                                    size_t resolved_size,
                                    int *incompatible)
{
    static const char *default_paths[] = {
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/local/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/usr/local/lib64",
        "/lib",
        "/usr/lib",
        "/usr/local/lib"
    };
    size_t i;
    *incompatible = 0;

    /* DT_NEEDED values containing a slash require loader token/path semantics. */
    if (name == NULL || name[0] == '\0' || strchr(name, '/') != NULL) {
        return 0;
    }
    for (i = 0; i < sizeof(default_paths) / sizeof(default_paths[0]); ++i) {
        int probe = gs_dep_probe_library_directory(default_paths[i], name,
                                                    resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    for (i = 0; i < context->search_path_count; ++i) {
        int probe = gs_dep_probe_library_directory(context->search_paths[i],
                                                    name, resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    return 0;
}


static int gs_dep_tree_visit(gs_dep_tree_context_t *context,
                             const char *path,
                             size_t depth,
                             int64_t node_id,
                             const char **ancestors,
                             size_t ancestor_count)
{
    sqlite3_stmt *query = NULL;
    gs_dependency_scan_result_t scan;
    int64_t evidence_cursor = 0;
    char **names = NULL;
    size_t name_count = 0;
    size_t i;
    int rc;
    int processing_failed;

    if (depth > GS_DEP_TREE_MAX_DEPTH ||
        gs_dep_tree_evidence_cursor(context->db, &evidence_cursor) != 0) {
        return -1;
    }
    {
        gs_dependency_manager_t manager;
        manager.database = context->db;
        if (gs_dependency_scan_elf(&manager, path, "TREE",
                                   context->graph_key, &scan) != 0) {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCAN_FAILED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc == SQLITE_OK) {
            sqlite3_bind_int64(update, 1, node_id);
            (void)sqlite3_step(update);
        }
        sqlite3_finalize(update);
            context->result->unresolved_count++;
            return 0;
        }
    }

    names = calloc(GS_DEP_MAX_NEEDED, sizeof(*names));
    if (names == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2(context->db,
        "SELECT DISTINCT d.name FROM dependency_evidence e"
        " JOIN dependencies d ON d.id=e.dependency_id"
        " WHERE e.id>?1 AND e.artifact_path=?2"
        " AND e.detail='ELF DT_NEEDED entry' ORDER BY d.name;",
        -1, &query, NULL);
    if (rc != SQLITE_OK) {
        free(names);
        return -1;
    }
    sqlite3_bind_int64(query, 1, evidence_cursor);
    sqlite3_bind_text(query, 2, path, -1, SQLITE_TRANSIENT);
    while ((rc = sqlite3_step(query)) == SQLITE_ROW) {
        const unsigned char *raw_name = sqlite3_column_text(query, 0);
        const char *name = raw_name != NULL ? (const char *)raw_name : "";
        if (name_count >= GS_DEP_MAX_NEEDED) {
            rc = SQLITE_TOOBIG;
            break;
        }
        names[name_count] = strdup(name);
        if (names[name_count] == NULL) {
            rc = SQLITE_NOMEM;
            break;
        }
        name_count++;
    }
    sqlite3_finalize(query);
    query = NULL;
    if (rc != SQLITE_DONE) {
        for (i = 0; i < name_count; ++i) {
            free(names[i]);
        }
        free(names);
        return -1;
    }

    for (i = 0; i < name_count; ++i) {
        const char *name = names[i];
        char resolved[PATH_MAX] = "";
        int incompatible = 0;
        int found;
        size_t ancestor_index;
        int cycle = 0;
        int64_t child_id = 0;
        int created = 0;

        found = gs_dep_tree_resolve_name(context, name, resolved,
                                         sizeof(resolved), &incompatible);
        if (found == 1) {
            if (strcmp(path, resolved) == 0) {
                cycle = 1;
            }
            for (ancestor_index = 0; ancestor_index < ancestor_count;
                 ++ancestor_index) {
                if (strcmp(ancestors[ancestor_index], resolved) == 0) {
                    cycle = 1;
                    break;
                }
            }
            if (gs_dep_tree_find_node(context, resolved, &child_id) < 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (cycle) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "CYCLE",
                                          "Dependency points to a node on the active traversal path.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                context->result->cycle_count++;
                continue;
            }
            if (child_id != 0) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "SHARED",
                                          "This library node was already visited elsewhere in the graph.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (depth >= GS_DEP_TREE_MAX_DEPTH ||
                context->result->node_count >= GS_DEP_TREE_MAX_NODES) {
                context->result->unresolved_count++;
                if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                          "LIMIT_REACHED",
                                          "Configured traversal depth or node limit reached.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (gs_dep_tree_add_node(context, resolved, name, depth + 1,
                                     "DISCOVERED", &child_id, &created) != 0 ||
                gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                     "RESOLVED",
                                     "ELF64 x86_64 ET_DYN candidate found; ABI remains unverified.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (created) {
                const char *next_ancestors[GS_DEP_TREE_MAX_DEPTH + 1];
                if (ancestor_count > GS_DEP_TREE_MAX_DEPTH) {
                    rc = SQLITE_TOOBIG;
                    break;
                }
                for (ancestor_index = 0; ancestor_index < ancestor_count;
                     ++ancestor_index) {
                    next_ancestors[ancestor_index] = ancestors[ancestor_index];
                }
                next_ancestors[ancestor_count] = path;
                if (gs_dep_tree_visit(context, resolved, depth + 1,
                                      child_id, next_ancestors,
                                      ancestor_count + 1) != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
            }
        } else if (incompatible) {
            context->result->incompatible_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "INCOMPATIBLE",
                                      "A matching filename exists but is not an ELF64 little-endian x86_64 ET_DYN object.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        } else {
            context->result->unresolved_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "UNKNOWN",
                                      "SONAME was not found in configured probe paths, or requires loader path semantics not yet implemented.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        }
    }
    processing_failed = (i < name_count);
    for (i = 0; i < name_count; ++i) {
        free(names[i]);
    }
    free(names);
    if (processing_failed) {
        return -1;
    }
    {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCANNED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc != SQLITE_OK) {
            return -1;
        }
        sqlite3_bind_int64(update, 1, node_id);
        rc = sqlite3_step(update);
        sqlite3_finalize(update);
        if (rc != SQLITE_DONE) {
            return -1;
        }
    }
    return 0;
}

int gs_dependency_build_tree(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *root_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_tree_result_t *result)
{
    sqlite3 *db;
    sqlite3_stmt *stmt = NULL;
    gs_dep_tree_context_t context;
    int64_t root_node_id = 0;
    int created = 0;
    int rc;
    size_t i;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        root_path == NULL || root_path[0] == '\0' || result == NULL ||
        search_path_count > GS_DEP_MAX_EXTRA_SEARCH_PATHS ||
        (search_path_count > 0 && search_paths == NULL)) {
        return -1;
    }
    for (i = 0; i < search_path_count; ++i) {
        if (search_paths[i] == NULL || search_paths[i][0] != '/') {
            return -1;
        }
    }
    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;
    memset(&context, 0, sizeof(context));
    context.db = db;
    context.search_paths = search_paths;
    context.search_path_count = search_path_count;
    context.result = result;

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_graphs"
        "(consumer_kind,consumer_id,root_path,status)"
        " VALUES(?1,?2,?3,'UNKNOWN');",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 3, root_path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    stmt = NULL;
    if (rc != SQLITE_DONE) {
        return -1;
    }
    context.graph_id = sqlite3_last_insert_rowid(db);
    result->graph_id = context.graph_id;
    (void)snprintf(context.graph_key, sizeof(context.graph_key), "%lld",
                   (long long)context.graph_id);

    if (gs_dep_tree_add_node(&context, root_path, NULL, 0, "ROOT",
                             &root_node_id, &created) != 0 || !created) {
        return -1;
    }
    {
        const char *ancestors[1];
        if (gs_dep_tree_visit(&context, root_path, 0, root_node_id,
                              ancestors, 0) != 0) {
            result->status = GS_DEP_UNKNOWN;
            return -1;
        }
    }
    result->status = result->incompatible_count > 0 ?
                     GS_DEP_INCOMPATIBLE : GS_DEP_UNKNOWN;
    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_graphs SET status=?1 WHERE id=?2;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, gs_dependency_status_string(result->status),
                      -1, SQLITE_STATIC);
    sqlite3_bind_int64(stmt, 2, context.graph_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

int gs_dependency_tree_get_counts(gs_dependency_manager_t *manager,
                                  int64_t graph_id,
                                  int64_t *node_count,
                                  int64_t *edge_count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;
    if (manager == NULL || manager->database == NULL || graph_id <= 0 ||
        node_count == NULL || edge_count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
        "SELECT (SELECT COUNT(*) FROM dependency_graph_nodes WHERE graph_id=?1),"
        " (SELECT COUNT(*) FROM dependency_graph_edges WHERE graph_id=?1);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, graph_id);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *node_count = sqlite3_column_int64(stmt, 0);
        *edge_count = sqlite3_column_int64(stmt, 1);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}


int gs_dependency_evidence_count(gs_dependency_manager_t *manager,
                                 int64_t *count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;

    if (manager == NULL || manager->database == NULL || count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
                            "SELECT COUNT(*) FROM dependency_evidence;",
                            -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *count = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

const char *gs_dependency_status_string(gs_dependency_status_t status)
{
    switch (status) {
    case GS_DEP_READY:
        return "READY";
    case GS_DEP_MISSING:
        return "MISSING";
    case GS_DEP_INCOMPATIBLE:
        return "INCOMPATIBLE";
    case GS_DEP_NEEDS_ACTION:
        return "NEEDS_ACTION";
    case GS_DEP_UNKNOWN:
    default:
        return "UNKNOWN";
    }
}
) == NULL) {
                    (void)snprintf(expanded, sizeof(expanded), "%s", part); usable = 1;
                }
            }
            if (usable) state = "PROBE_PATH";
            sqlite3_reset(insert); sqlite3_clear_bindings(insert);
            sqlite3_bind_int64(insert, 1, context->graph_id); sqlite3_bind_int64(insert, 2, node_id);
            sqlite3_bind_text(insert, 3, tags[i], -1, SQLITE_STATIC);
            sqlite3_bind_text(insert, 4, part, -1, SQLITE_TRANSIENT);
            if (usable) sqlite3_bind_text(insert, 5, expanded, -1, SQLITE_TRANSIENT); else sqlite3_bind_null(insert, 5);
            sqlite3_bind_text(insert, 6, state, -1, SQLITE_STATIC);
            if (sqlite3_step(insert) != SQLITE_DONE) goto done;
            if (saveptr == NULL || *saveptr == '\0') break;
            part = strtok_r(NULL, ":", &saveptr);
            if (part == NULL) break;
        } while (1);
    }
    result = 0;
done:
    sqlite3_finalize(insert);
    if (fd >= 0) close(fd);
    free(phdrs); free(dynamic_data); free(strings);
    return result;
}

static int gs_dep_tree_resolve_name(gs_dep_tree_context_t *context,
                                    const char *name,
                                    char *resolved,
                                    size_t resolved_size,
                                    int *incompatible)
{
    static const char *default_paths[] = {
        "/lib/x86_64-linux-gnu",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/local/lib/x86_64-linux-gnu",
        "/lib64",
        "/usr/lib64",
        "/usr/local/lib64",
        "/lib",
        "/usr/lib",
        "/usr/local/lib"
    };
    size_t i;
    *incompatible = 0;

    /* DT_NEEDED values containing a slash require loader token/path semantics. */
    if (name == NULL || name[0] == '\0' || strchr(name, '/') != NULL) {
        return 0;
    }
    for (i = 0; i < sizeof(default_paths) / sizeof(default_paths[0]); ++i) {
        int probe = gs_dep_probe_library_directory(default_paths[i], name,
                                                    resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    for (i = 0; i < context->search_path_count; ++i) {
        int probe = gs_dep_probe_library_directory(context->search_paths[i],
                                                    name, resolved, resolved_size);
        if (probe == 1) {
            return 1;
        }
        if (probe < 0) {
            *incompatible = 1;
        }
    }
    return 0;
}


static int gs_dep_tree_visit(gs_dep_tree_context_t *context,
                             const char *path,
                             size_t depth,
                             int64_t node_id,
                             const char **ancestors,
                             size_t ancestor_count)
{
    sqlite3_stmt *query = NULL;
    gs_dependency_scan_result_t scan;
    int64_t evidence_cursor = 0;
    char **names = NULL;
    size_t name_count = 0;
    size_t i;
    int rc;
    int processing_failed;

    if (depth > GS_DEP_TREE_MAX_DEPTH ||
        gs_dep_tree_evidence_cursor(context->db, &evidence_cursor) != 0) {
        return -1;
    }
    {
        gs_dependency_manager_t manager;
        manager.database = context->db;
        if (gs_dependency_scan_elf(&manager, path, "TREE",
                                   context->graph_key, &scan) != 0) {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCAN_FAILED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc == SQLITE_OK) {
            sqlite3_bind_int64(update, 1, node_id);
            (void)sqlite3_step(update);
        }
        sqlite3_finalize(update);
            context->result->unresolved_count++;
            return 0;
        }
    }

    names = calloc(GS_DEP_MAX_NEEDED, sizeof(*names));
    if (names == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2(context->db,
        "SELECT DISTINCT d.name FROM dependency_evidence e"
        " JOIN dependencies d ON d.id=e.dependency_id"
        " WHERE e.id>?1 AND e.artifact_path=?2"
        " AND e.detail='ELF DT_NEEDED entry' ORDER BY d.name;",
        -1, &query, NULL);
    if (rc != SQLITE_OK) {
        free(names);
        return -1;
    }
    sqlite3_bind_int64(query, 1, evidence_cursor);
    sqlite3_bind_text(query, 2, path, -1, SQLITE_TRANSIENT);
    while ((rc = sqlite3_step(query)) == SQLITE_ROW) {
        const unsigned char *raw_name = sqlite3_column_text(query, 0);
        const char *name = raw_name != NULL ? (const char *)raw_name : "";
        if (name_count >= GS_DEP_MAX_NEEDED) {
            rc = SQLITE_TOOBIG;
            break;
        }
        names[name_count] = strdup(name);
        if (names[name_count] == NULL) {
            rc = SQLITE_NOMEM;
            break;
        }
        name_count++;
    }
    sqlite3_finalize(query);
    query = NULL;
    if (rc != SQLITE_DONE) {
        for (i = 0; i < name_count; ++i) {
            free(names[i]);
        }
        free(names);
        return -1;
    }

    for (i = 0; i < name_count; ++i) {
        const char *name = names[i];
        char resolved[PATH_MAX] = "";
        int incompatible = 0;
        int found;
        size_t ancestor_index;
        int cycle = 0;
        int64_t child_id = 0;
        int created = 0;

        found = gs_dep_tree_resolve_name(context, name, resolved,
                                         sizeof(resolved), &incompatible);
        if (found == 1) {
            if (strcmp(path, resolved) == 0) {
                cycle = 1;
            }
            for (ancestor_index = 0; ancestor_index < ancestor_count;
                 ++ancestor_index) {
                if (strcmp(ancestors[ancestor_index], resolved) == 0) {
                    cycle = 1;
                    break;
                }
            }
            if (gs_dep_tree_find_node(context, resolved, &child_id) < 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (cycle) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "CYCLE",
                                          "Dependency points to a node on the active traversal path.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                context->result->cycle_count++;
                continue;
            }
            if (child_id != 0) {
                if (gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                          "SHARED",
                                          "This library node was already visited elsewhere in the graph.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (depth >= GS_DEP_TREE_MAX_DEPTH ||
                context->result->node_count >= GS_DEP_TREE_MAX_NODES) {
                context->result->unresolved_count++;
                if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                          "LIMIT_REACHED",
                                          "Configured traversal depth or node limit reached.") != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
                continue;
            }
            if (gs_dep_tree_add_node(context, resolved, name, depth + 1,
                                     "DISCOVERED", &child_id, &created) != 0 ||
                gs_dep_tree_add_edge(context, node_id, name, child_id, 1,
                                     "RESOLVED",
                                     "ELF64 x86_64 ET_DYN candidate found; ABI remains unverified.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
            if (created) {
                const char *next_ancestors[GS_DEP_TREE_MAX_DEPTH + 1];
                if (ancestor_count > GS_DEP_TREE_MAX_DEPTH) {
                    rc = SQLITE_TOOBIG;
                    break;
                }
                for (ancestor_index = 0; ancestor_index < ancestor_count;
                     ++ancestor_index) {
                    next_ancestors[ancestor_index] = ancestors[ancestor_index];
                }
                next_ancestors[ancestor_count] = path;
                if (gs_dep_tree_visit(context, resolved, depth + 1,
                                      child_id, next_ancestors,
                                      ancestor_count + 1) != 0) {
                    rc = SQLITE_ERROR;
                    break;
                }
            }
        } else if (incompatible) {
            context->result->incompatible_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "INCOMPATIBLE",
                                      "A matching filename exists but is not an ELF64 little-endian x86_64 ET_DYN object.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        } else {
            context->result->unresolved_count++;
            if (gs_dep_tree_add_edge(context, node_id, name, 0, 0,
                                      "UNKNOWN",
                                      "SONAME was not found in configured probe paths, or requires loader path semantics not yet implemented.") != 0) {
                rc = SQLITE_ERROR;
                break;
            }
        }
    }
    processing_failed = (i < name_count);
    for (i = 0; i < name_count; ++i) {
        free(names[i]);
    }
    free(names);
    if (processing_failed) {
        return -1;
    }
    {
        sqlite3_stmt *update = NULL;
        rc = sqlite3_prepare_v2(context->db,
            "UPDATE dependency_graph_nodes SET state='SCANNED' WHERE id=?1;",
            -1, &update, NULL);
        if (rc != SQLITE_OK) {
            return -1;
        }
        sqlite3_bind_int64(update, 1, node_id);
        rc = sqlite3_step(update);
        sqlite3_finalize(update);
        if (rc != SQLITE_DONE) {
            return -1;
        }
    }
    return 0;
}

int gs_dependency_build_tree(
    gs_dependency_manager_t *manager,
    const char *consumer_kind,
    const char *consumer_id,
    const char *root_path,
    const char *const *search_paths,
    size_t search_path_count,
    gs_dependency_tree_result_t *result)
{
    sqlite3 *db;
    sqlite3_stmt *stmt = NULL;
    gs_dep_tree_context_t context;
    int64_t root_node_id = 0;
    int created = 0;
    int rc;
    size_t i;

    if (manager == NULL || manager->database == NULL ||
        consumer_kind == NULL || consumer_kind[0] == '\0' ||
        consumer_id == NULL || consumer_id[0] == '\0' ||
        root_path == NULL || root_path[0] == '\0' || result == NULL ||
        search_path_count > GS_DEP_MAX_EXTRA_SEARCH_PATHS ||
        (search_path_count > 0 && search_paths == NULL)) {
        return -1;
    }
    for (i = 0; i < search_path_count; ++i) {
        if (search_paths[i] == NULL || search_paths[i][0] != '/') {
            return -1;
        }
    }
    memset(result, 0, sizeof(*result));
    result->status = GS_DEP_UNKNOWN;
    db = (sqlite3 *)manager->database;
    memset(&context, 0, sizeof(context));
    context.db = db;
    context.search_paths = search_paths;
    context.search_path_count = search_path_count;
    context.result = result;

    rc = sqlite3_prepare_v2(db,
        "INSERT INTO dependency_graphs"
        "(consumer_kind,consumer_id,root_path,status)"
        " VALUES(?1,?2,?3,'UNKNOWN');",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, consumer_kind, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, consumer_id, -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 3, root_path, -1, SQLITE_TRANSIENT);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    stmt = NULL;
    if (rc != SQLITE_DONE) {
        return -1;
    }
    context.graph_id = sqlite3_last_insert_rowid(db);
    result->graph_id = context.graph_id;
    (void)snprintf(context.graph_key, sizeof(context.graph_key), "%lld",
                   (long long)context.graph_id);

    if (gs_dep_tree_add_node(&context, root_path, NULL, 0, "ROOT",
                             &root_node_id, &created) != 0 || !created) {
        return -1;
    }
    {
        const char *ancestors[1];
        if (gs_dep_tree_visit(&context, root_path, 0, root_node_id,
                              ancestors, 0) != 0) {
            result->status = GS_DEP_UNKNOWN;
            return -1;
        }
    }
    result->status = result->incompatible_count > 0 ?
                     GS_DEP_INCOMPATIBLE : GS_DEP_UNKNOWN;
    rc = sqlite3_prepare_v2(db,
        "UPDATE dependency_graphs SET status=?1 WHERE id=?2;",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_text(stmt, 1, gs_dependency_status_string(result->status),
                      -1, SQLITE_STATIC);
    sqlite3_bind_int64(stmt, 2, context.graph_id);
    rc = sqlite3_step(stmt);
    sqlite3_finalize(stmt);
    return rc == SQLITE_DONE ? 0 : -1;
}

int gs_dependency_tree_get_counts(gs_dependency_manager_t *manager,
                                  int64_t graph_id,
                                  int64_t *node_count,
                                  int64_t *edge_count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;
    if (manager == NULL || manager->database == NULL || graph_id <= 0 ||
        node_count == NULL || edge_count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
        "SELECT (SELECT COUNT(*) FROM dependency_graph_nodes WHERE graph_id=?1),"
        " (SELECT COUNT(*) FROM dependency_graph_edges WHERE graph_id=?1);",
        -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    sqlite3_bind_int64(stmt, 1, graph_id);
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *node_count = sqlite3_column_int64(stmt, 0);
        *edge_count = sqlite3_column_int64(stmt, 1);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}


int gs_dependency_evidence_count(gs_dependency_manager_t *manager,
                                 int64_t *count)
{
    sqlite3_stmt *stmt = NULL;
    int rc;

    if (manager == NULL || manager->database == NULL || count == NULL) {
        return -1;
    }
    rc = sqlite3_prepare_v2((sqlite3 *)manager->database,
                            "SELECT COUNT(*) FROM dependency_evidence;",
                            -1, &stmt, NULL);
    if (rc != SQLITE_OK) {
        return -1;
    }
    rc = sqlite3_step(stmt);
    if (rc == SQLITE_ROW) {
        *count = sqlite3_column_int64(stmt, 0);
        sqlite3_finalize(stmt);
        return 0;
    }
    sqlite3_finalize(stmt);
    return -1;
}

const char *gs_dependency_status_string(gs_dependency_status_t status)
{
    switch (status) {
    case GS_DEP_READY:
        return "READY";
    case GS_DEP_MISSING:
        return "MISSING";
    case GS_DEP_INCOMPATIBLE:
        return "INCOMPATIBLE";
    case GS_DEP_NEEDS_ACTION:
        return "NEEDS_ACTION";
    case GS_DEP_UNKNOWN:
    default:
        return "UNKNOWN";
    }
}

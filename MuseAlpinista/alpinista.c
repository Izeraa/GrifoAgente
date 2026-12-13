// MuseAlpinista — Rust tester in C.
// Light, command line only: prepares an Alpine container with
// Rust inside, compiles and tests isolated, captures output.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int run(const char *cmd) {
    printf("[alpinista] %s\n", cmd);
    return system(cmd);
}

int main(int argc, char **argv) {
    const char *project = argc > 1 ? argv[1] : ".";
    char cmd[1024];
    // build the mountain once
    if (run("docker image inspect musealpinista >/dev/null 2>&1") != 0) {
        if (run("docker build -t musealpinista MuseAlpinista") != 0) {
            fprintf(stderr, "error: could not build the container\n");
            return 1;
        }
    }
    snprintf(cmd, sizeof(cmd),
        "docker run --rm -v \"%s:/work\" -w /work musealpinista cargo test", project);
    return run(cmd);
}

// --- cgroup: the container underneath the container ---
// Docker is cgroup + namespaces in a costume. We define the
// cgroup directly in C: create the group, limit memory and
// CPU, put the process inside. The false VM, light.
#include <sys/stat.h>
#include <unistd.h>

static int write_file(const char *path, const char *value) {
    FILE *f = fopen(path, "w");
    if (!f) return -1;
    fprintf(f, "%s", value);
    fclose(f);
    return 0;
}

int alpinista_cgroup(const char *name, const char *memory_max) {
    char path[512];
    snprintf(path, sizeof(path), "/sys/fs/cgroup/%s", name);
    mkdir(path, 0755);
    char limit[512];
    snprintf(limit, sizeof(limit), "%s/memory.max", path);
    if (write_file(limit, memory_max) != 0) return -1;
    char procs[512];
    snprintf(procs, sizeof(procs), "%s/cgroup.procs", path);
    char pid[32];
    snprintf(pid, sizeof(pid), "%d", getpid());
    return write_file(procs, pid);
}

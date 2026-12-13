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

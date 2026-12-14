#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
#include <dirent.h>
#include <stdio.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <unistd.h>

static int has_process_name(const char *expected, const char *forbidden)
{
    DIR *directory = opendir("/proc");
    struct dirent *entry;
    int found = 0;
    if (directory == NULL) return 0;
    while ((entry = readdir(directory)) != NULL) {
        char path[128], name[64];
        FILE *file;
        if (entry->d_name[0] < '0' || entry->d_name[0] > '9') continue;
        if (snprintf(path, sizeof(path), "/proc/%s/comm", entry->d_name) <= 0)
            continue;
        file = fopen(path, "r");
        if (file == NULL) continue;
        if (fgets(name, sizeof(name), file) != NULL) {
            char *newline = strchr(name, '\n');
            if (newline != NULL) *newline = '\0';
            if (strcmp(name, expected) == 0) found = 1;
            if (strcmp(name, forbidden) == 0) {
                fclose(file);
                closedir(directory);
                return 0;
            }
        }
        fclose(file);
    }
    closedir(directory);
    return found;
}

int main(int argc, char **argv)
{
    struct stat st;
    if (argc != 3 || getpid() != 2) return 10;
    if (prctl(PR_SET_NAME, (unsigned long)argv[1], 0, 0, 0) != 0) return 11;
    if (stat("/proc/1", &st) != 0 || stat("/proc/self", &st) != 0) return 12;
    return has_process_name(argv[1], argv[2]) ? 0 : 13;
}

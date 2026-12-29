// A small parent avoids counting the Python interpreter's RSS in wait4.
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static double seconds(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec + ts.tv_nsec / 1e9;
}

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    double start = seconds();
    pid_t pid = fork();
    if (pid == 0) {
        execv(argv[1], argv + 1);
        perror("execv");
        _exit(127);
    }
    struct rusage usage;
    int status;
    if (pid < 0 || wait4(pid, &status, 0, &usage) < 0) {
        perror("fork or wait4");
        return 1;
    }
    double elapsed = seconds() - start;
    if (!WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    // stdout is /dev/null. Unexpected stderr from a reader invalidates the run.
    fprintf(stderr, "%.9f %ld\n", elapsed, usage.ru_maxrss);
    return 0;
}

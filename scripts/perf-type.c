// Types one letter into one program, a number of times: the keys of
// `perf-typing.sh`. They are posted to the process named and to no
// other, so a key can never land in whatever window a person has in
// front. macOS lets a program post keys only once a person has
// allowed it under Accessibility, and this says so where it has not.
//
// perf-type PID KEYS
#include <ApplicationServices/ApplicationServices.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

// The key that types `a` on every layout Flux is measured with.
#define KEY_A ((CGKeyCode)0)
#define HELD_MICROSECONDS 9000
// A gap that is no whole number of frames at 60 or at 120 a second,
// and that changes from key to key, so the keys fall at every point
// between two frames and not always at the same one.
#define GAP_MICROSECONDS 113000
#define GAP_STEP_MICROSECONDS 3700
#define GAP_STEPS 9

static int post(pid_t pid, bool down) {
    CGEventRef key = CGEventCreateKeyboardEvent(NULL, KEY_A, down);
    if (key == NULL) {
        return 0;
    }
    CGEventPostToPid(pid, key);
    CFRelease(key);
    return 1;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: perf-type PID KEYS\n");
        return 2;
    }
    pid_t pid = (pid_t)strtol(argv[1], NULL, 10);
    long keys = strtol(argv[2], NULL, 10);
    if (pid <= 0 || keys <= 0) {
        fprintf(stderr, "perf-type: PID and KEYS are numbers above 0\n");
        return 2;
    }
    if (!CGPreflightPostEventAccess()) {
        // Asked once, so that macOS shows its own question and lists
        // what started this under Accessibility, where a person can
        // allow it: without the asking there is nothing there to allow.
        CGRequestPostEventAccess();
        fprintf(stderr, "perf-type: macOS does not let this post keys: allow what started it under "
                        "System Settings, Privacy & Security, Accessibility\n");
        return 3;
    }
    for (long typed = 0; typed < keys; typed++) {
        if (!post(pid, true)) {
            fprintf(stderr, "perf-type: a key could not be made\n");
            return 1;
        }
        usleep(HELD_MICROSECONDS);
        if (!post(pid, false)) {
            fprintf(stderr, "perf-type: a key could not be made\n");
            return 1;
        }
        usleep(GAP_MICROSECONDS + (useconds_t)(typed % GAP_STEPS) * GAP_STEP_MICROSECONDS);
    }
    return 0;
}

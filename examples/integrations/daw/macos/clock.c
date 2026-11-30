#include <CoreMIDI/CoreMIDI.h>
#include <errno.h>
#include <math.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern char **environ;

enum { Pulse = 0xf8, Start = 0xfa, Stop = 0xfc, MinimumPulses = 96 };

typedef struct {
    uint8_t status;
    uint64_t time_ns;
} Event;

static pthread_mutex_t trace_lock = PTHREAD_MUTEX_INITIALIZER;
static Event trace[512];
static size_t event_count;
static size_t pulse_count;

static uint64_t monotonic_ns(void) {
    return clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
}

static int compare_doubles(const void *left, const void *right) {
    double a = *(const double *)left;
    double b = *(const double *)right;
    return (a > b) - (a < b);
}

static int wait_for_capture(pid_t child) {
    const struct timespec pause = {0, 10 * 1000 * 1000};
    const uint64_t deadline = monotonic_ns() + UINT64_C(6) * 1000 * 1000 * 1000;
    while (monotonic_ns() < deadline) {
        pthread_mutex_lock(&trace_lock);
        size_t captured = pulse_count;
        pthread_mutex_unlock(&trace_lock);
        if (captured >= MinimumPulses) break;
        int status;
        if (waitpid(child, &status, WNOHANG) != 0) return -1;
        nanosleep(&pause, NULL);
    }

    if (kill(child, SIGINT) != 0) return -1;
    const uint64_t shutdown = monotonic_ns() + UINT64_C(3) * 1000 * 1000 * 1000;
    while (monotonic_ns() < shutdown) {
        int status;
        pid_t done = waitpid(child, &status, WNOHANG);
        if (done < 0) return -1;
        if (done == child) return WIFEXITED(status) ? WEXITSTATUS(status) : -1;
        nanosleep(&pause, NULL);
    }
    kill(child, SIGKILL);
    waitpid(child, NULL, 0);
    return -1;
}

static int report(void) {
    size_t start = event_count;
    size_t stop = 0;
    for (size_t i = 0; i < event_count; ++i) {
        if (trace[i].status == Start && start == event_count) start = i;
        if (trace[i].status == Stop) stop = i;
    }
    if (start >= stop) {
        fprintf(stderr, "Expected MIDI Start, clock, and Stop. Captured %zu messages.\n", event_count);
        return 1;
    }

    double errors[sizeof(trace) / sizeof(trace[0])];
    size_t intervals = 0;
    uint64_t first = 0;
    uint64_t previous = 0;
    for (size_t i = start + 1; i < stop; ++i) {
        if (trace[i].status != Pulse) continue;
        const uint64_t current = trace[i].time_ns;
        if (first == 0) first = current;
        if (previous != 0) {
            const double interval_ms = (double)(current - previous) / 1e6;
            errors[intervals++] = fabs(interval_ms - 1000.0 / 48.0);
        }
        previous = current;
    }
    if (intervals + 1 < MinimumPulses || previous <= first) {
        fprintf(stderr, "Captured too few ordered MIDI clock pulses.\n");
        return 1;
    }
    const double elapsed = (double)(previous - first) / 1e9;
    const double bpm = (double)intervals * 60.0 / (24 * elapsed);
    qsort(errors, intervals, sizeof(errors[0]), compare_doubles);
    printf("CoreMIDI Start, %zu pulses, Stop. BPM %.3f, p95 arrival error %.3f ms, maximum %.3f ms.\n",
           intervals + 1, bpm, errors[intervals * 95 / 100], errors[intervals - 1]);
    return !(bpm >= 119.0 && bpm <= 121.0);
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: %s NEUME SCORE AUDIO_PROFILE\n", argv[0]);
        return 2;
    }

    char port_name[64];
    snprintf(port_name, sizeof(port_name), "Neume clock probe %ld", (long)getpid());
    CFStringRef label = CFStringCreateWithCString(NULL, port_name, kCFStringEncodingUTF8);
    MIDIClientRef client;
    OSStatus status = MIDIClientCreate(label, NULL, NULL, &client);
    if (status != noErr) {
        fprintf(stderr, "CoreMIDI client creation failed with OSStatus %d.\n", status);
        CFRelease(label);
        return 1;
    }

    MIDIEndpointRef endpoint;
    status = MIDIDestinationCreateWithProtocol(client, label, kMIDIProtocol_1_0, &endpoint,
                                               ^(const MIDIEventList *list, void *source) {
        (void)source;
        const MIDIEventPacket *packet = &list->packet[0];
        pthread_mutex_lock(&trace_lock);
        for (UInt32 p = 0; p < list->numPackets; ++p) {
            const uint64_t arrival = monotonic_ns();
            for (UInt32 w = 0; w < packet->wordCount; ++w) {
                const uint32_t word = packet->words[w];
                const uint8_t kind = (uint8_t)(word >> 16);
                if ((word >> 28) != 1 || (kind != Start && kind != Stop && kind != Pulse)) continue;
                if (event_count == sizeof(trace) / sizeof(trace[0])) break;
                trace[event_count++] = (Event){kind, arrival};
                if (kind == Pulse) ++pulse_count;
            }
            packet = MIDIEventPacketNext(packet);
        }
        pthread_mutex_unlock(&trace_lock);
    });
    CFRelease(label);
    if (status != noErr) {
        fprintf(stderr, "CoreMIDI virtual destination failed with OSStatus %d.\n", status);
        MIDIClientDispose(client);
        return 1;
    }

    char *child_arguments[] = {
        argv[1], "play", argv[2], "--audio-profile", argv[3],
        "--midi-clock-master", port_name, "--bpm", "120", "--quiet", NULL
    };
    pid_t child;
    int result = posix_spawnp(&child, argv[1], NULL, NULL, child_arguments, environ);
    if (result == 0) {
        result = wait_for_capture(child);
    } else {
        errno = result;
        perror("launch neume");
    }
    if (result == 0) {
        pthread_mutex_lock(&trace_lock);
        result = report();
        pthread_mutex_unlock(&trace_lock);
    } else {
        fprintf(stderr, "Neume failed to complete the MIDI clock run.\n");
    }
    MIDIEndpointDispose(endpoint);
    MIDIClientDispose(client);
    return result != 0;
}

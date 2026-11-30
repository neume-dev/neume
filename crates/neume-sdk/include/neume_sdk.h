#ifndef NEUME_SDK_H
#define NEUME_SDK_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NEUME_SDK_VERSION 1
#define NEUME_SDK_MAX_TRACKS 16
#define NEUME_SDK_MAX_BLOCK_FRAMES 2048
#define NEUME_SDK_MAX_PACKET_EVENTS 16
#define NEUME_SDK_MAX_QUEUED_EVENTS 256

typedef struct neume_renderer neume_renderer;

typedef struct {
    const char *preset;
    uint8_t channel;
} neume_track_config;

enum {
    NEUME_OK = 0,
    NEUME_INVALID_ARGUMENT = 1,
    NEUME_INVALID_PACKET = 2,
    NEUME_QUEUE_FULL = 3,
    NEUME_UNSUPPORTED_EVENT = 4,
    NEUME_TIMELINE_REJECTED = 5,
    NEUME_WRONG_WINDOW = 6,
    NEUME_RENDER_FAULT = 7
};

/* All calls on an instance must be serialized by its host. Only render
 * belongs in the audio callback. Create copies the track presets. A channel
 * is assigned at most once, and the array order defines dense packet handles.
 * Every accepted packet uses a frame window at the output sample rate. */
int32_t neume_renderer_create(uint32_t sample_rate, uint32_t max_block_frames,
                              const neume_track_config *tracks, uint16_t track_count,
                              uint32_t epoch, uint32_t generation, uint64_t start_frame,
                              neume_renderer **out);

/* Interpret the note keys under a registered tuning table, e.g. "sruti_22".
 * A null name selects ordinary 12-EDO. The renderer copies the name and
 * keeps it across generation and epoch cuts. */
int32_t neume_renderer_create_tuned(uint32_t sample_rate, uint32_t max_block_frames,
                                    const neume_track_config *tracks, uint16_t track_count,
                                    const char *tuning, uint32_t epoch, uint32_t generation,
                                    uint64_t start_frame, neume_renderer **out);

/* The packet is borrowed only for admission. The renderer copies notes and
 * built-in synth field values. Field IDs, handle targets and units come from
 * the prepared schedule manifest. */
int32_t neume_renderer_admit(neume_renderer *renderer, const uint8_t *packet,
                             size_t length);

/* Stage and admit a silent-prepared successor, then arm it once coverage is
 * complete. At the switch frame all old voices and queued events retire. */
int32_t neume_renderer_stage(neume_renderer *renderer, uint32_t generation,
                             uint64_t activation_frame, uint64_t ready_through);
int32_t neume_renderer_arm(neume_renderer *renderer);

/* Recover from seek, underrun or stop by advancing the epoch. A sample-rate
 * change requires a newly created renderer. */
int32_t neume_renderer_reset(neume_renderer *renderer, uint32_t epoch,
                             uint32_t generation, uint64_t start_frame);

/* Write into two disjoint caller-owned arrays of `frames` writable floats.
 * Zero frames is a no-op at the current frame and allows null output buffers.
 * For a valid buffer pair and frame count, a rejected window writes silence.
 * An underrun latches a fault until reset. */
int32_t neume_renderer_render(neume_renderer *renderer, uint64_t start_frame,
                              uint32_t frames, float *left, float *right);

/* Destroy exactly once, outside the render callback. Null is valid. */
void neume_renderer_destroy(neume_renderer *renderer);

#ifdef __cplusplus
}
#endif

#endif

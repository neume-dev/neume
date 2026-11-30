#include "neume_render_batch.h"
#include "neume_sdk.h"

#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define BLOCK 257
#define CAPACITY (NEUME_RENDER_BATCH_HEADER_BYTES + NEUME_SDK_MAX_PACKET_EVENTS * NEUME_RENDER_EVENT_BYTES)

static void write_u32(uint8_t *bytes, uint32_t value) {
    for (size_t i = 0; i < 4; ++i) {
        bytes[i] = (uint8_t)(value >> (i * 8));
    }
}

static void empty_packet(uint8_t *bytes, uint32_t generation, uint32_t start, uint32_t end) {
    memset(bytes, 0, NEUME_RENDER_BATCH_HEADER_BYTES);
    memcpy(bytes, "NEUB", 4);
    bytes[4] = NEUME_RENDER_BATCH_VERSION;
    write_u32(bytes + 8, 1);
    write_u32(bytes + 12, generation);
    write_u32(bytes + 24, start);
    write_u32(bytes + 32, end);
    write_u32(bytes + 40, neume_render_batch_crc(bytes, NEUME_RENDER_BATCH_HEADER_BYTES));
}

static void reject_invalid_packets(const uint8_t *bytes, size_t length, uint16_t handles) {
    /* The Rust encoder supplies this vector. Decode from an unaligned address. */
    uint8_t copy[CAPACITY + 1];
    uint8_t *modified = copy + 1;
    neume_render_batch_view view;
    memcpy(modified, bytes, length);
    assert(neume_render_batch_decode(modified, length, NEUME_SDK_MAX_PACKET_EVENTS, handles, &view) == 0);
    assert(neume_render_batch_decode(modified, length - 1, NEUME_SDK_MAX_PACKET_EVENTS, handles, &view) == NEUME_RENDER_BATCH_LAYOUT);
    assert(neume_render_batch_event_at(&view, view.count, NULL) == NEUME_RENDER_BATCH_EVENT);
    modified[4] = 99;
    assert(neume_render_batch_decode(modified, length, NEUME_SDK_MAX_PACKET_EVENTS, handles, &view) == NEUME_RENDER_BATCH_UNKNOWN_VERSION);
    modified[4] = bytes[4];
    modified[40] ^= 1;
    assert(neume_render_batch_decode(modified, length, NEUME_SDK_MAX_PACKET_EVENTS, handles, &view) == NEUME_RENDER_BATCH_CHECKSUM);
    assert(view.count > 0);
    assert(neume_render_batch_decode(bytes, length, 0, handles, &view) == NEUME_RENDER_BATCH_CAPACITY);
    assert(neume_render_batch_decode(bytes, length, NEUME_SDK_MAX_PACKET_EVENTS, 0, &view) == NEUME_RENDER_BATCH_EVENT);
    modified[NEUME_RENDER_BATCH_HEADER_BYTES + 14] = 99;
    write_u32(modified + 40, neume_render_batch_crc(modified, length));
    assert(neume_render_batch_decode(modified, length, NEUME_SDK_MAX_PACKET_EVENTS, handles, &view) == NEUME_RENDER_BATCH_EVENT);
}

static void render_cut(neume_renderer *renderer, uint32_t boundary) {
    uint8_t packet[NEUME_RENDER_BATCH_HEADER_BYTES];
    assert(neume_renderer_stage(renderer, 2, boundary, boundary + BLOCK) == NEUME_OK);
    assert(neume_renderer_arm(renderer) == NEUME_TIMELINE_REJECTED);
    empty_packet(packet, 2, boundary, boundary + BLOCK);
    assert(neume_renderer_admit(renderer, packet, sizeof packet) == NEUME_OK);
    assert(neume_renderer_arm(renderer) == NEUME_OK);
}

static void print_receipt(uint32_t rate, const char *tuning, uint16_t tracks,
                          uint32_t packets, size_t notes, size_t parameters,
                          uint64_t sounding_samples) {
    printf("%lu Hz, %s, %u tracks, %lu packets, %zu note-ons, %zu parameters, %llu sounding stereo samples\n",
           (unsigned long)rate, tuning, (unsigned)tracks, (unsigned long)packets,
           notes, parameters, (unsigned long long)sounding_samples);
}

int main(int argc, char **argv) {
    assert(argc == 4 || argc == 5);
    FILE *packet_file = fopen(argv[1], "rb");
    FILE *tracks_file = fopen(argv[2], "r");
    assert(packet_file != NULL && tracks_file != NULL);
    const uint32_t rate = (uint32_t)strtoul(argv[3], NULL, 10);
    assert(rate == 44100 || rate == 48000);
    unsigned long end = 0;
    char names[NEUME_SDK_MAX_TRACKS][64];
    neume_track_config tracks[NEUME_SDK_MAX_TRACKS];
    uint16_t count = 0;
    assert(fscanf(tracks_file, "%lu", &end) == 1 && end == rate * 2);
    unsigned channel;
    while (count < NEUME_SDK_MAX_TRACKS && fscanf(tracks_file, "%u %63s", &channel, names[count]) == 2) {
        assert(channel < 16);
        tracks[count].channel = (uint8_t)channel;
        tracks[count].preset = names[count];
        ++count;
    }
    assert(feof(tracks_file) && fclose(tracks_file) == 0);

    neume_renderer *renderer = NULL;
    if (argc == 5) {
        assert(neume_renderer_create_tuned(rate, BLOCK, tracks, count, "unknown", 1, 1, 0,
                                           &renderer) == NEUME_INVALID_ARGUMENT);
        assert(renderer == NULL);
        assert(neume_renderer_create_tuned(rate, BLOCK, tracks, count, argv[4], 1, 1, 0,
                                           &renderer) == NEUME_OK);
    } else {
        assert(neume_renderer_create(rate, BLOCK, tracks, count, 1, 1, 0, &renderer) == NEUME_OK);
    }
    assert(renderer != NULL);
    /* The renderer uses its copied configuration even after caller data changes. */
    memset(names, 0, sizeof names);
    assert(neume_renderer_render(renderer, 0, 0, NULL, NULL) == NEUME_OK);
    assert(neume_renderer_render(renderer, 1, 0, NULL, NULL) == NEUME_WRONG_WINDOW);

    uint8_t packet[CAPACITY];
    uint8_t first[CAPACITY];
    size_t first_size = 0;
    uint64_t coverage = 0;
    uint32_t sequence = 0;
    size_t notes = 0;
    size_t parameters = 0;
    uint64_t first_note = UINT64_MAX;
    size_t header_length;
    while ((header_length = fread(packet, 1, NEUME_RENDER_BATCH_HEADER_BYTES, packet_file)) != 0) {
        assert(header_length == NEUME_RENDER_BATCH_HEADER_BYTES);
        const uint16_t events = neume_read_u16le(packet + 20);
        assert(events <= NEUME_SDK_MAX_PACKET_EVENTS);
        const size_t payload = (size_t)events * NEUME_RENDER_EVENT_BYTES;
        const size_t size = NEUME_RENDER_BATCH_HEADER_BYTES + payload;
        assert(fread(packet + NEUME_RENDER_BATCH_HEADER_BYTES, 1, payload, packet_file) == payload);
        neume_render_batch_view view;
        assert(neume_render_batch_decode(packet, size, NEUME_SDK_MAX_PACKET_EVENTS, count, &view) == 0);
        assert(view.epoch == 1 && view.generation == 1 && view.sequence == sequence++);
        assert(view.start_frame == coverage);
        coverage = view.end_frame;
        assert(neume_renderer_admit(renderer, packet, size) == NEUME_OK);
        assert(neume_renderer_admit(renderer, packet, size) == NEUME_TIMELINE_REJECTED);
        if (first_size == 0) {
            first_size = size;
            memcpy(first, packet, size);
            reject_invalid_packets(first, first_size, count);
        }
        for (uint16_t index = 0; index < view.count; ++index) {
            neume_render_event event;
            assert(neume_render_batch_event_at(&view, index, &event) == 0);
            if (event.tag == NEUME_EVENT_NOTE_ON) {
                if (first_note == UINT64_MAX) {
                    first_note = event.frame;
                }
                ++notes;
            } else if (event.tag == NEUME_EVENT_PARAMETER) {
                ++parameters;
                continue;
            } else {
                assert(event.tag == NEUME_EVENT_NOTE_OFF);
            }
            assert(event.channel == tracks[event.handle].channel);
        }
    }
    assert(fclose(packet_file) == 0);
    assert(coverage == end && notes > 0 && sequence > 0);
    assert(argc == 5 ? parameters > 200 : parameters == 0);

    /* Render the score up to a generation cut at the middle of a block. */
    const uint32_t boundary = (uint32_t)end - 2 * BLOCK + 123;
    assert(first_note < boundary);
    render_cut(renderer, boundary);
    float left[BLOCK], right[BLOCK];
    assert(neume_renderer_render(renderer, 0, BLOCK + 1, left, right) == NEUME_INVALID_ARGUMENT);
    assert(neume_renderer_render(renderer, 0, BLOCK, left, left) == NEUME_INVALID_ARGUMENT);
    assert(neume_renderer_render(renderer, 1, BLOCK, left, right) == NEUME_WRONG_WINDOW);
    uint64_t sounding = 0;
    uint32_t frame = 0;
    while (frame < boundary) {
        assert(neume_renderer_render(renderer, frame, BLOCK, left, right) == NEUME_OK);
        for (uint32_t i = 0; i < BLOCK; ++i) {
            const int audible = fabsf(left[i]) > 1e-7f || fabsf(right[i]) > 1e-7f;
            assert(isfinite(left[i]) && isfinite(right[i]));
            if (frame + i < first_note || frame + i >= boundary) {
                assert(!audible);
            }
            sounding += (uint64_t)audible;
        }
        frame += BLOCK;
    }
    assert(sounding > 100);

    /* Exhaust staged coverage, recover through reset, and reject the old epoch. */
    assert(neume_renderer_render(renderer, frame, BLOCK, left, right) == NEUME_RENDER_FAULT);
    for (uint32_t i = 0; i < BLOCK; ++i) {
        assert(left[i] == 0.0f && right[i] == 0.0f);
    }
    assert(neume_renderer_reset(renderer, 1, 1, 0) == NEUME_TIMELINE_REJECTED);
    assert(neume_renderer_reset(renderer, 2, 1, 0) == NEUME_OK);
    assert(neume_renderer_admit(renderer, first, first_size) == NEUME_TIMELINE_REJECTED);
    neume_renderer_destroy(renderer);
    print_receipt(rate, argc == 5 ? argv[4] : "12-EDO", count, sequence, notes, parameters, sounding);
    return 0;
}

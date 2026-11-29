#ifndef NEUME_RENDER_BATCH_H
#define NEUME_RENDER_BATCH_H

#include <stddef.h>
#include <stdint.h>

/* Wire format shared with neume-engine::render_batch. This decoder has no
 * heap, host byte-order or aligned-load requirement. */
#define NEUME_RENDER_BATCH_VERSION 1
#define NEUME_RENDER_BATCH_HEADER_BYTES 48
#define NEUME_RENDER_EVENT_BYTES 24

enum {
    NEUME_RENDER_BATCH_OK = 0,
    NEUME_RENDER_BATCH_LAYOUT = 1,
    NEUME_RENDER_BATCH_UNKNOWN_VERSION = 2,
    NEUME_RENDER_BATCH_CAPACITY = 3,
    NEUME_RENDER_BATCH_CHECKSUM = 4,
    NEUME_RENDER_BATCH_COVERAGE = 5,
    NEUME_RENDER_BATCH_EVENT = 6,
    NEUME_RENDER_BATCH_ORDER = 7
};

enum {
    NEUME_EVENT_NOTE_OFF = 1,
    NEUME_EVENT_CONTROL_CHANGE = 2,
    NEUME_EVENT_PITCH_BEND = 3,
    NEUME_EVENT_CHANNEL_PRESSURE = 4,
    NEUME_EVENT_PARAMETER = 5,
    NEUME_EVENT_NOTE_ON = 6
};

typedef struct {
    const uint8_t *records;
    uint64_t start_frame;
    uint64_t end_frame;
    uint32_t epoch;
    uint32_t generation;
    uint32_t sequence;
    uint16_t count;
} neume_render_batch_view;

typedef struct {
    uint64_t frame;
    uint32_t ordinal;
    uint32_t payload;
    uint32_t extra;
    uint16_t handle;
    uint8_t tag;
    uint8_t channel;
} neume_render_event;

static inline uint16_t neume_read_u16le(const uint8_t *bytes) {
    return (uint16_t)((uint16_t)bytes[0] | (uint16_t)bytes[1] << 8);
}

static inline uint32_t neume_read_u32le(const uint8_t *bytes) {
    return (uint32_t)neume_read_u16le(bytes) | (uint32_t)neume_read_u16le(bytes + 2) << 16;
}

static inline uint64_t neume_read_u64le(const uint8_t *bytes) {
    return (uint64_t)neume_read_u32le(bytes) | (uint64_t)neume_read_u32le(bytes + 4) << 32;
}

/* CRC-32/ISO-HDLC, skipping the checksum field at [40, 44). */
static inline uint32_t neume_render_batch_crc(const uint8_t *bytes, size_t length) {
    uint32_t crc = UINT32_MAX;
    for (size_t i = 0; i < length; ++i) {
        if (i >= 40 && i < 44) {
            continue;
        }
        crc ^= bytes[i];
        for (uint8_t bit = 0; bit < 8; ++bit) {
            const uint32_t mask = UINT32_C(0) - (crc & UINT32_C(1));
            crc = (crc >> 1) ^ (UINT32_C(0xEDB88320) & mask);
        }
    }
    return crc ^ UINT32_MAX;
}

/* The view must come from decode. Its packet remains borrowed and immutable. */
static inline int neume_render_batch_event_at(const neume_render_batch_view *view,
                                               uint16_t index, neume_render_event *out) {
    if (view == NULL || out == NULL || index >= view->count) {
        return NEUME_RENDER_BATCH_EVENT;
    }
    const uint8_t *record = view->records + (size_t)index * NEUME_RENDER_EVENT_BYTES;
    out->frame = neume_read_u64le(record);
    out->ordinal = neume_read_u32le(record + 8);
    out->handle = neume_read_u16le(record + 12);
    out->tag = record[14];
    out->channel = record[15];
    out->payload = neume_read_u32le(record + 16);
    out->extra = neume_read_u32le(record + 20);
    return NEUME_RENDER_BATCH_OK;
}

static inline int neume_render_event_valid(const neume_render_event *event) {
    if (event->channel > 15 || (event->tag != NEUME_EVENT_PARAMETER && event->extra != 0)) {
        return 0;
    }
    const uint32_t payload = event->payload;
    const int midi_pair = (payload & UINT32_C(0xffff8080)) == 0;
    switch (event->tag) {
    case NEUME_EVENT_NOTE_OFF:
    case NEUME_EVENT_CHANNEL_PRESSURE:
        return payload <= 127;
    case NEUME_EVENT_CONTROL_CHANGE:
        return midi_pair;
    case NEUME_EVENT_PITCH_BEND:
        return payload <= 16383;
    case NEUME_EVENT_PARAMETER:
        return event->channel == 0 && event->extra <= UINT16_MAX &&
               (payload & UINT32_C(0x7f800000)) != UINT32_C(0x7f800000);
    case NEUME_EVENT_NOTE_ON:
        return midi_pair && (payload >> 8) != 0;
    default:
        return 0;
    }
}

static inline uint8_t neume_render_event_priority(uint8_t tag) {
    if (tag == NEUME_EVENT_NOTE_OFF) {
        return 0;
    }
    return tag == NEUME_EVENT_NOTE_ON ? 2 : 1;
}

/* Validate one complete packet against the receiver's resource limits. The
 * returned view borrows the packet and is written only on success. */
static inline int neume_render_batch_decode(const uint8_t *bytes, size_t length,
                                             uint16_t max_events, uint16_t handles,
                                             neume_render_batch_view *out) {
    if (bytes == NULL || out == NULL || length < NEUME_RENDER_BATCH_HEADER_BYTES ||
        bytes[0] != 'N' || bytes[1] != 'E' || bytes[2] != 'U' || bytes[3] != 'B' ||
        neume_read_u16le(bytes + 6) != 0 || neume_read_u16le(bytes + 22) != 0 ||
        neume_read_u32le(bytes + 44) != 0) {
        return NEUME_RENDER_BATCH_LAYOUT;
    }
    if (neume_read_u16le(bytes + 4) != NEUME_RENDER_BATCH_VERSION) {
        return NEUME_RENDER_BATCH_UNKNOWN_VERSION;
    }
    const uint16_t count = neume_read_u16le(bytes + 20);
    if (count > max_events) {
        return NEUME_RENDER_BATCH_CAPACITY;
    }
    const size_t payload = length - NEUME_RENDER_BATCH_HEADER_BYTES;
    if (payload % NEUME_RENDER_EVENT_BYTES != 0 || payload / NEUME_RENDER_EVENT_BYTES != count) {
        return NEUME_RENDER_BATCH_LAYOUT;
    }
    if (neume_render_batch_crc(bytes, length) != neume_read_u32le(bytes + 40)) {
        return NEUME_RENDER_BATCH_CHECKSUM;
    }
    const neume_render_batch_view view = {
        bytes + NEUME_RENDER_BATCH_HEADER_BYTES,
        neume_read_u64le(bytes + 24), neume_read_u64le(bytes + 32),
        neume_read_u32le(bytes + 8), neume_read_u32le(bytes + 12), neume_read_u32le(bytes + 16), count
    };
    if (view.start_frame >= view.end_frame) {
        return NEUME_RENDER_BATCH_COVERAGE;
    }
    uint64_t last_frame = 0;
    uint8_t last_priority = 0;
    uint32_t last_ordinal = 0;
    for (uint16_t i = 0; i < count; ++i) {
        neume_render_event event;
        neume_render_batch_event_at(&view, i, &event);
        if (event.frame < view.start_frame || event.frame >= view.end_frame ||
            event.handle >= handles || !neume_render_event_valid(&event)) {
            return NEUME_RENDER_BATCH_EVENT;
        }
        const uint8_t priority = neume_render_event_priority(event.tag);
        if (i != 0 && (event.frame < last_frame ||
                       (event.frame == last_frame && (priority < last_priority ||
                        (priority == last_priority && event.ordinal <= last_ordinal))))) {
            return NEUME_RENDER_BATCH_ORDER;
        }
        last_frame = event.frame;
        last_priority = priority;
        last_ordinal = event.ordinal;
    }
    *out = view;
    return NEUME_RENDER_BATCH_OK;
}

#endif

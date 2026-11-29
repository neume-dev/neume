#pragma once

#include "neume_render_batch.h"
#include "voice_bank.h"

class PreparedScore {
 public:
  static constexpr size_t maximum_events = 128;

  // Admission runs before the board starts its audio callback.
  bool admit(const uint8_t* bytes, size_t length, uint16_t handles, uint64_t end_frame) {
    count_ = 0;
    cursor_ = 0;
    frame_ = 0;
    end_ = 0;
    if (end_frame == 0 || end_frame > VoiceBank::sample_rate * 10) return false;
    uint64_t coverage = 0;
    uint32_t sequence = 0;
    size_t count = 0;
    uint8_t active[16][16] = {};
    unsigned sounding = 0;
    while (length >= NEUME_RENDER_BATCH_HEADER_BYTES) {
      const size_t packet = NEUME_RENDER_BATCH_HEADER_BYTES
          + NEUME_RENDER_EVENT_BYTES * neume_read_u16le(bytes + 20);
      neume_render_batch_view view{};
      if (packet > length || neume_render_batch_decode(bytes, packet, 16, handles, &view) != 0
          || view.epoch != 1 || view.generation != 1 || view.sequence != sequence
          || view.start_frame != coverage || view.end_frame > end_frame
          || count + view.count > maximum_events) return false;
      for (uint16_t index = 0; index < view.count; ++index) {
        neume_render_event event{};
        if (neume_render_batch_event_at(&view, index, &event) != 0 ||
            (event.tag != NEUME_EVENT_NOTE_ON && event.tag != NEUME_EVENT_NOTE_OFF)) return false;
        const unsigned key = event.payload & 127;
        const auto bit = static_cast<uint8_t>(1U << (key % 8));
        auto& keys = active[event.channel][key / 8];
        if (event.tag == NEUME_EVENT_NOTE_ON) {
          if (keys & bit || sounding == VoiceBank::voices) return false;
          keys |= bit;
          ++sounding;
        } else {
          if (!(keys & bit)) return false;
          keys &= ~bit;
          --sounding;
        }
        events_[count++] = event;
      }
      coverage = view.end_frame;
      ++sequence;
      bytes += packet;
      length -= packet;
    }
    if (length || !count || sounding || coverage != end_frame) return false;
    count_ = count;
    end_ = coverage;
    return true;
  }

  void sample(VoiceBank& bank, float& left, float& right) {
    if (frame_ >= end_) {
      if (frame_ == end_ && end_ != 0) {
        bank.all_off();
        ++frame_;
      }
      left = 0.0f;
      right = 0.0f;
      return;
    }
    while (cursor_ < count_ && events_[cursor_].frame == frame_) {
      const auto& event = events_[cursor_++];
      const auto key = static_cast<uint8_t>(event.payload & 127);
      if (event.tag == NEUME_EVENT_NOTE_ON) {
        bank.note_on(event.channel, key, static_cast<uint8_t>(event.payload >> 8));
      } else {
        bank.note_off(event.channel, key);
      }
    }
    bank.sample(left, right);
    ++frame_;
  }

 private:
  neume_render_event events_[maximum_events] = {};
  size_t count_ = 0;
  size_t cursor_ = 0;
  uint64_t frame_ = 0;
  uint64_t end_ = 0;
};

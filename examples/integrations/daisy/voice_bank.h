#pragma once

#include <cmath>
#include <cstddef>
#include <cstdint>

class VoiceBank {
 public:
  static constexpr unsigned sample_rate = 48000;
  static constexpr unsigned voices = 8;

  void prepare() {
    for (unsigned note = 0; note < 128; ++note) {
      step_[note] = 440.0f / sample_rate * std::exp2((static_cast<int>(note) - 69) / 12.0f);
    }
  }

  void note_on(uint8_t channel, uint8_t note, uint8_t velocity) {
    if (note >= 128 || velocity == 0 || velocity >= 128) return;
    unsigned slot = next_;
    for (unsigned i = 0; i < voices; ++i) {
      if (state_[i].envelope == 0.0f || matches(state_[i], channel, note)) {
        slot = i;
        break;
      }
    }
    state_[slot] = {channel, note, sample_rate * 10, 0.0f, velocity / 127.0f};
    next_ = (slot + 1) % voices;
  }

  void note_off(uint8_t channel, uint8_t note) {
    for (auto& voice : state_) {
      if (matches(voice, channel, note)) voice.remaining = 0;
    }
  }

  void all_off() {
    for (auto& voice : state_) voice = {};
  }

  void set_brightness(uint8_t value) { brightness_ = value / 127.0f; }

  void sample(float& left, float& right) {
    left = 0.0f;
    right = 0.0f;
    for (auto& voice : state_) {
      if (voice.envelope == 0.0f) continue;
      const float triangle = 1.0f - 4.0f * std::fabs(voice.phase - 0.5f);
      const float squared = triangle * triangle;
      const float value = 0.09f * voice.envelope * triangle * (1.0f - brightness_ + brightness_ * squared);
      if ((voice.channel & 1) == 0) {
        left += value;
        right += 0.5f * value;
      } else {
        left += 0.5f * value;
        right += value;
      }
      voice.phase += step_[voice.note];
      if (voice.phase >= 1.0f) voice.phase -= 1.0f;
      if (voice.remaining) {
        --voice.remaining;
      } else {
        voice.envelope *= 0.995f;
        if (voice.envelope < 0.0001f) voice.envelope = 0.0f;
      }
    }
  }

 private:
  struct Voice {
    uint8_t channel;
    uint8_t note;
    uint32_t remaining;
    float phase;
    float envelope;
  };

  static bool matches(const Voice& voice, uint8_t channel, uint8_t note) {
    return voice.envelope != 0.0f && voice.channel == channel && voice.note == note;
  }

  Voice state_[voices] = {};
  float step_[128] = {};
  unsigned next_ = 0;
  float brightness_ = 0.0f;
};

#pragma once

#include <stddef.h>
#include <stdint.h>

namespace neume_controller {

constexpr uint32_t lease_ms = 250;
constexpr size_t payload_size = 15;
constexpr size_t packet_size = payload_size + 3;

enum Kind : uint8_t { hello = 1, heartbeat, arm, led, stop, ack = 128 };

struct Message {
  uint8_t kind;
  uint64_t session;
  uint16_t sequence;
  uint8_t value;
};

inline uint16_t crc(const uint8_t* data, size_t size) {
  uint16_t result = 0xffff;
  for (size_t index = 0; index < size; ++index) {
    result ^= static_cast<uint16_t>(data[index]) << 8;
    for (uint8_t bit = 0; bit < 8; ++bit) {
      result = (result & 0x8000) ? (result << 1) ^ 0x1021 : result << 1;
    }
  }
  return result;
}

inline void encode(const Message& message, uint8_t (&packet)[packet_size]) {
  uint8_t payload[payload_size] = {0x4e, 1, message.kind};
  for (uint8_t index = 0; index < 8; ++index) {
    payload[3 + index] = static_cast<uint8_t>(message.session >> (8 * index));
  }
  payload[11] = static_cast<uint8_t>(message.sequence);
  payload[12] = static_cast<uint8_t>(message.sequence >> 8);
  payload[13] = message.value;
  // The board identity is included in the CRC and checked by both sides.
  payload[14] = 1;

  // The fixed-width COBS body always has one extra byte before the delimiter.
  uint8_t raw[payload_size + 2];
  for (size_t index = 0; index < payload_size; ++index) raw[index] = payload[index];
  const uint16_t sum = crc(payload, payload_size);
  raw[payload_size] = static_cast<uint8_t>(sum);
  raw[payload_size + 1] = static_cast<uint8_t>(sum >> 8);
  size_t code_at = 0;
  uint8_t run = 1;
  for (size_t index = 0; index < sizeof(raw); ++index) {
    if (raw[index] == 0) {
      packet[code_at] = run;
      code_at = index + 1;
      run = 1;
    } else {
      packet[index + 1] = raw[index];
      ++run;
    }
  }
  packet[code_at] = run;
}

// The delimiter is processed separately so an overlong frame cannot be
// mistaken for a valid suffix.
class Decoder {
 public:
  bool push(uint8_t byte, Message& message) {
    if (byte != 0) {
      if (size_ == sizeof(buffer_)) overflow_ = true;
      else buffer_[size_++] = byte;
      return false;
    }
    const bool complete = !overflow_ && size_ == sizeof(buffer_);
    size_ = 0;
    overflow_ = false;
    if (!complete) return false;

    uint8_t raw[payload_size + 2] = {};
    size_t input = 0;
    size_t output = 0;
    while (input < sizeof(buffer_)) {
      const uint8_t run = buffer_[input++];
      if (run == 0 || run - 1U > sizeof(buffer_) - input ||
          run - 1U > sizeof(raw) - output) return false;
      for (uint8_t index = 1; index < run; ++index) raw[output++] = buffer_[input++];
      if (input < sizeof(buffer_)) {
        if (output == sizeof(raw)) return false;
        raw[output++] = 0;
      }
    }
    if (output != sizeof(raw) || raw[0] != 0x4e || raw[1] != 1 || raw[14] != 1) return false;
    if (crc(raw, payload_size) != (raw[payload_size] | (raw[payload_size + 1] << 8))) return false;

    message = {raw[2], 0, static_cast<uint16_t>(raw[11] | (raw[12] << 8)), raw[13]};
    for (uint8_t index = 0; index < 8; ++index) {
      message.session |= static_cast<uint64_t>(raw[3 + index]) << (8 * index);
    }
    return true;
  }

 private:
  uint8_t buffer_[packet_size] = {};
  size_t size_ = 0;
  bool overflow_ = false;
};

class Lease {
 public:
  void poll(uint32_t now) {
    if (session_ && now - refreshed_ >= lease_ms) clear();
  }

  bool accept(const Message& message, uint32_t now) {
    poll(now);
    if (message.kind == hello && message.sequence == 0 && message.value == 0) {
      if (message.session == 0) return false;
      if (session_ != 0) return message.session == session_ && previous_.kind == hello;
      if (message.session == previous_session_) return false;
      session_ = message.session;
    } else {
      if (session_ == 0 || session_ != message.session) return false;
      if (message.sequence == previous_.sequence) {
        return message.kind == previous_.kind && message.value == previous_.value;
      }
      if (previous_.sequence == UINT16_MAX || message.sequence != previous_.sequence + 1) return false;
      switch (message.kind) {
        case heartbeat:
          if (message.value != 0) return false;
          break;
        case arm:
          if (message.value != 0) return false;
          armed_ = true;
          break;
        case led:
          if (!armed_ || message.value > 1) return false;
          lit_ = message.value == 1;
          break;
        case stop:
          if (message.value != 0) return false;
          armed_ = false;
          lit_ = false;
          break;
        default:
          return false;
      }
    }
    previous_ = message;
    refreshed_ = now;
    return true;
  }

  bool lit() const { return lit_; }

  void clear() {
    if (session_) previous_session_ = session_;
    session_ = 0;
    armed_ = false;
    lit_ = false;
  }

 private:
  Message previous_ = {};
  uint64_t session_ = 0;
  uint64_t previous_session_ = 0;
  uint32_t refreshed_ = 0;
  bool armed_ = false;
  bool lit_ = false;
};

}  // namespace neume_controller

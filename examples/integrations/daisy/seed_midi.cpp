#include "daisy_seed.h"
#include "voice_bank.h"

#include <atomic>

namespace {

daisy::DaisySeed seed;
daisy::MidiUsbHandler midi;
VoiceBank bank;

struct NoteCommand {
  uint8_t operation;
  uint8_t channel;
  uint8_t note;
  uint8_t value;
};

constexpr unsigned max_commands = 32;
NoteCommand commands[max_commands] = {};
std::atomic<unsigned char> head{0};
std::atomic<unsigned char> tail{0};
std::atomic<bool> panic{false};
static_assert(ATOMIC_CHAR_LOCK_FREE == 2 && ATOMIC_BOOL_LOCK_FREE == 2,
              "the audio callback requires lock-free queue cursors");

void enqueue(NoteCommand command) {
  const unsigned write_at = head.load(std::memory_order_relaxed);
  const auto next = static_cast<unsigned char>((write_at + 1) % max_commands);
  if (next == tail.load(std::memory_order_acquire)) {
    panic.store(true, std::memory_order_release);
    return;
  }
  commands[write_at] = command;
  head.store(next, std::memory_order_release);
}

void audio(daisy::AudioHandle::InputBuffer, daisy::AudioHandle::OutputBuffer out, size_t frames) {
  const unsigned end = head.load(std::memory_order_acquire);
  if (panic.exchange(false, std::memory_order_acq_rel)) {
    bank.all_off();
    tail.store(static_cast<unsigned char>(end), std::memory_order_release);
  } else {
    for (unsigned at = tail.load(std::memory_order_relaxed); at != end;) {
      const auto command = commands[at];
      if (command.operation == 0x90) bank.note_on(command.channel, command.note, command.value);
      if (command.operation == 0x80) bank.note_off(command.channel, command.note);
      if (command.operation == 0xb0) bank.set_brightness(command.value);
      at = (at + 1) % max_commands;
      tail.store(static_cast<unsigned char>(at), std::memory_order_release);
    }
  }
  for (size_t frame = 0; frame < frames; ++frame) bank.sample(out[0][frame], out[1][frame]);
}

}  // namespace

int main() {
  seed.Init();
  seed.SetAudioSampleRate(daisy::SaiHandle::Config::SampleRate::SAI_48KHZ);
  seed.SetAudioBlockSize(64);
  bank.prepare();
  daisy::MidiUsbHandler::Config config;
  config.transport_config.periph = daisy::MidiUsbTransport::Config::INTERNAL;
  midi.Init(config);
  midi.StartReceive();
  seed.StartAudio(audio);

  for (;;) {
    midi.Listen();
    for (unsigned budget = 0; budget < max_commands && midi.HasEvents(); ++budget) {
      const auto event = midi.PopEvent();
      const auto channel = static_cast<uint8_t>(event.channel);
      const uint8_t key = event.data[0];
      const uint8_t value = event.data[1];
      if (event.type == daisy::NoteOff || (event.type == daisy::NoteOn && value == 0)) {
        enqueue({0x80, channel, key, value});
      } else if (event.type == daisy::NoteOn) {
        enqueue({0x90, channel, key, value});
      } else if (event.type == daisy::ControlChange && key == 74 && value < 128) {
        enqueue({0xb0, channel, key, value});
      } else if ((event.type == daisy::ControlChange || event.type == daisy::ChannelMode)
                 && (key == 120 || key == 123)) {
        panic.store(true, std::memory_order_release);
      }
    }
  }
}

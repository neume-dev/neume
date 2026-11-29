#include "daisy_seed.h"
#include "prepared_score.h"
#include "prepared_score_data.h"

namespace {

daisy::DaisySeed seed;
VoiceBank bank;
PreparedScore score;

void audio(daisy::AudioHandle::InputBuffer, daisy::AudioHandle::OutputBuffer out, size_t frames) {
  for (size_t frame = 0; frame < frames; ++frame) score.sample(bank, out[0][frame], out[1][frame]);
}

}  // namespace

int main() {
  seed.Init();
  seed.SetAudioSampleRate(daisy::SaiHandle::Config::SampleRate::SAI_48KHZ);
  seed.SetAudioBlockSize(64);
  bank.prepare();
  const bool ready = score.admit(score_packets, sizeof(score_packets), score_handles, score_end);
  seed.SetLed(!ready);
  if (ready) seed.StartAudio(audio);
  for (;;) daisy::System::Delay(100);
}

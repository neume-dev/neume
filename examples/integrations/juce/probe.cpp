#include "Processor.hpp"

#include <cmath>
#include <iostream>

namespace {

void require(bool accepted, const char* message) {
    if (!accepted) throw std::runtime_error(message);
}

void verify(PreviewProcessor& processor, neume::Fixture fixture, unsigned rate) {
    processor.prepareToPlay(rate, 128);
    require(processor.select(fixture).isEmpty(), "Could not select a bundled preview");
    const auto preview = PreviewProcessor::readFixture(fixture, rate);
    if (fixture == neume::Fixture::yamanInTeental) {
        require(preview.tuning && std::string_view(preview.tuning) == "sruti_22",
                "Yaman did not select the owner tuning");
        require(std::any_of(preview.events.begin(), preview.events.end(), [](const auto& event) {
            return event.tag == NEUME_EVENT_PARAMETER;
        }), "Yaman preview is missing prepared automation");
    }
    neume::Playback direct(preview);
    juce::MidiBuffer midi;
    juce::AudioBuffer<float> empty(2, 0);
    processor.processBlock(empty, midi);
    juce::AudioBuffer<float> oversized(2, NEUME_SDK_MAX_BLOCK_FRAMES + 1);
    oversized.addSample(0, 0, 1.0f);
    processor.processBlock(oversized, midi);
    require(oversized.getMagnitude(0, oversized.getNumSamples()) == 0.0f,
            "Oversized JUCE block was not cleared");

    const std::array<int, 7> partitions{1, 64, 257, 128, 511, 17, 2048};
    std::array<float, NEUME_SDK_MAX_BLOCK_FRAMES> left{};
    std::array<float, NEUME_SDK_MAX_BLOCK_FRAMES> right{};
    uint64_t delivered = 0;
    float peak = 0.0f;
    for (size_t block = 0; delivered < preview.frames + 128; ++block) {
        const auto frames = partitions[block % partitions.size()];
        juce::AudioBuffer<float> output(2, frames);
        processor.processBlock(output, midi);
        require(direct.render(left.data(), right.data(), frames) == NEUME_OK,
                "Direct render failed");
        for (int frame = 0; frame < frames; ++frame) {
            const auto actualLeft = output.getSample(0, frame);
            const auto actualRight = output.getSample(1, frame);
            require(std::abs(actualLeft - left[frame]) <= 1e-6f &&
                    std::abs(actualRight - right[frame]) <= 1e-6f,
                    "JUCE and SDK output differ");
            peak = std::max(peak, std::abs(actualLeft));
        }
        delivered += frames;
    }
    require(peak > 0.001f, "Preview produced no sound");
    std::cout << neume::fixtureName(fixture) << " at " << rate
              << " Hz, " << preview.events.size() << " events, peak " << peak << '\n';
}

} // namespace

int main() {
    try {
        PreviewProcessor processor;
        for (const auto fixture : {neume::Fixture::cycleFlower, neume::Fixture::yamanInTeental}) {
            for (const auto rate : {44100, 48000}) verify(processor, fixture, rate);
            juce::MemoryBlock saved;
            processor.getStateInformation(saved);
            PreviewProcessor reopened;
            reopened.setStateInformation(saved.getData(), static_cast<int>(saved.getSize()));
            reopened.prepareToPlay(48000, 128);
            juce::MemoryBlock state;
            reopened.getStateInformation(state);
            require(saved == state, "The portable fixture ID did not survive state reload");
        }
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}

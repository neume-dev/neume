#ifndef NEUME_JUCE_PROCESSOR_HPP
#define NEUME_JUCE_PROCESSOR_HPP

#include <juce_audio_processors/juce_audio_processors.h>

#include "../shared/preview.hpp"

#include <mutex>

class PreviewProcessor final : public juce::AudioProcessor {
public:
    PreviewProcessor();

    const juce::String getName() const override { return "Neume Preview"; }
    bool acceptsMidi() const override { return false; }
    bool producesMidi() const override { return false; }
    double getTailLengthSeconds() const override { return 0.; }
    bool isBusesLayoutSupported(const BusesLayout& layout) const override;

    void prepareToPlay(double sampleRate, int expectedBlockFrames) override;
    void releaseResources() override {}
    using juce::AudioProcessor::processBlock;
    void processBlock(juce::AudioBuffer<float>& buffer, juce::MidiBuffer& midi) override;

    juce::AudioProcessorEditor* createEditor() override;
    bool hasEditor() const override { return true; }
    int getNumPrograms() override { return 1; }
    int getCurrentProgram() override { return 0; }
    void setCurrentProgram(int) override {}
    const juce::String getProgramName(int) override { return {}; }
    void changeProgramName(int, const juce::String&) override {}

    void getStateInformation(juce::MemoryBlock& destData) override;
    void setStateInformation(const void* data, int sizeInBytes) override;

    juce::String select(neume::Fixture fixture);
    static neume::Preview readFixture(neume::Fixture fixture, unsigned rate);

private:
    juce::String selectAtRate(neume::Fixture fixture, unsigned rate);

    std::mutex control;
    neume::PreparedSlot<neume::Playback> prepared;
    neume::Fixture selected = neume::Fixture::cycleFlower;
    std::atomic<unsigned> currentRate{0};
};

#endif

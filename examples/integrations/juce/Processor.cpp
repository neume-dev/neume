#include "Processor.hpp"

#include <BinaryData.h>

namespace {

const juce::String stateVersion = "neume.preview/1";

class PreviewEditor final : public juce::AudioProcessorEditor {
public:
    explicit PreviewEditor(PreviewProcessor& previewProcessor)
        : juce::AudioProcessorEditor(previewProcessor), processor(previewProcessor) {
        addAndMakeVisible(cycle);
        addAndMakeVisible(yaman);
        addAndMakeVisible(status);
        cycle.onClick = [this] { select(neume::Fixture::cycleFlower); };
        yaman.onClick = [this] { select(neume::Fixture::yamanInTeental); };
        status.setText("Choose a prepared score preview.", juce::dontSendNotification);
        setSize(410, 110);
    }

    void resized() override {
        auto area = getLocalBounds().reduced(14);
        auto row = area.removeFromTop(30);
        cycle.setBounds(row.removeFromLeft(170));
        row.removeFromLeft(8);
        yaman.setBounds(row);
        status.setBounds(area);
    }

private:
    void select(neume::Fixture fixture) {
        auto message = processor.select(fixture);
        if (message.isEmpty()) message = juce::String(neume::fixtureName(fixture)) + " prepared";
        status.setText(message, juce::dontSendNotification);
    }

    PreviewProcessor& processor;
    juce::TextButton cycle{"Cycle Flower"};
    juce::TextButton yaman{"Yaman in Teental"};
    juce::Label status;
};

std::string resource(const std::string& name) {
    int size = 0;
    const auto* data = BinaryData::getNamedResource(name.c_str(), size);
    if (!data || size <= 0) throw std::runtime_error("Missing bundled preview " + name);
    return {data, static_cast<size_t>(size)};
}

} // namespace

PreviewProcessor::PreviewProcessor()
    : juce::AudioProcessor(BusesProperties().withOutput("Stereo", juce::AudioChannelSet::stereo(), true)) {}

bool PreviewProcessor::isBusesLayoutSupported(const BusesLayout& layout) const {
    return layout.inputBuses.isEmpty() && layout.getMainOutputChannelSet() == juce::AudioChannelSet::stereo();
}

neume::Preview PreviewProcessor::readFixture(neume::Fixture fixture, unsigned rate) {
    auto name = std::string(neume::fixtureName(fixture));
    name.erase(std::remove(name.begin(), name.end(), '-'), name.end());
    name += std::to_string(rate);
    const bool tuned = fixture == neume::Fixture::yamanInTeental;
    if (tuned) name += "tuned";
    std::istringstream tracks(resource(name + "_tracks"));
    std::istringstream packets(resource(name + "_neub"));
    return neume::Preview::read(tracks, packets, rate, tuned);
}

juce::String PreviewProcessor::selectAtRate(neume::Fixture fixture, unsigned rate) {
    if (!neume::supportedRate(rate)) return "Set the host to 44.1 or 48 kHz";
    try {
        const auto preview = readFixture(fixture, rate);
        prepared.publish(std::make_unique<neume::Playback>(preview));
        selected = fixture;
        return {};
    } catch (const std::exception& error) {
        return juce::String::fromUTF8(error.what());
    }
}

juce::String PreviewProcessor::select(neume::Fixture fixture) {
    const std::lock_guard<std::mutex> lock(control);
    return selectAtRate(fixture, currentRate.load());
}

void PreviewProcessor::prepareToPlay(double sampleRate, int) {
    const std::lock_guard<std::mutex> lock(control);
    const unsigned rate = sampleRate == 44100. || sampleRate == 48000.
        ? static_cast<unsigned>(sampleRate) : 0;
    currentRate.store(rate);
    if (const auto failure = selectAtRate(selected, rate); !failure.isEmpty()) {
        juce::Logger::writeToLog(failure);
    }
}

void PreviewProcessor::processBlock(juce::AudioBuffer<float>& buffer, juce::MidiBuffer& midi) {
    juce::ScopedNoDenormals noDenormals;
    midi.clear();
    const int frames = buffer.getNumSamples();
    if (frames == 0) return;
    auto* playback = prepared.current();
    if (!playback || playback->sampleRate != currentRate.load() || buffer.getNumChannels() != 2) {
        buffer.clear();
        return;
    }
    const auto status = playback->render(buffer.getWritePointer(0), buffer.getWritePointer(1),
                                         static_cast<uint32_t>(frames));
    if (status != NEUME_OK) buffer.clear();
}

juce::AudioProcessorEditor* PreviewProcessor::createEditor() { return new PreviewEditor(*this); }

void PreviewProcessor::getStateInformation(juce::MemoryBlock& data) {
    const std::lock_guard<std::mutex> lock(control);
    juce::MemoryOutputStream output(data, false);
    output.writeString(stateVersion);
    output.writeString(neume::fixtureName(selected));
}

void PreviewProcessor::setStateInformation(const void* data, int size) {
    if (!data || size <= 0 || size > 64) return;
    juce::MemoryInputStream input(data, static_cast<size_t>(size), false);
    if (input.readString() != stateVersion) return;
    const auto score = input.readString();
    if (!input.isExhausted()) return;

    neume::Fixture fixture;
    if (score == neume::fixtureName(neume::Fixture::cycleFlower)) {
        fixture = neume::Fixture::cycleFlower;
    } else if (score == neume::fixtureName(neume::Fixture::yamanInTeental)) {
        fixture = neume::Fixture::yamanInTeental;
    } else {
        return;
    }

    const std::lock_guard<std::mutex> lock(control);
    const auto rate = currentRate.load();
    if (rate == 0) selected = fixture;
    else if (const auto failure = selectAtRate(fixture, rate); !failure.isEmpty()) {
        juce::Logger::writeToLog(failure);
    }
}

juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter() { return new PreviewProcessor; }

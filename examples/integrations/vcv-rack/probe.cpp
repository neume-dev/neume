#include "cv_preview.hpp"

#include <cmath>
#include <iostream>

int main(int argc, const char** argv) {
    if (argc != 2) return 2;
    try {
        for (const auto fixture : {neume::Fixture::cycleFlower, neume::Fixture::yamanInTeental}) {
            for (const auto rate : {44100, 48000}) {
                auto plan = neume::Preview::load(argv[1], fixture, rate);
                const auto events = plan.events;
                const auto frames = plan.frames;
                neume::CvPreview preview(std::move(plan));
                size_t index = 0;
                std::array<neume::Voltages, neume::CvPreview::maxVoices> first{};
                std::array<int, neume::CvPreview::maxVoices> keys{-1, -1, -1, -1};
                for (uint64_t frame = 0; frame < frames; ++frame) {
                    const auto& voltages = preview.step();
                    if (frame == 0) first = voltages;
                    while (index < events.size() && events[index].frame == frame) {
                        const auto& event = events[index++];
                        const auto key = static_cast<int>(event.payload & 127);
                        if (event.tag == NEUME_EVENT_NOTE_ON) keys[event.handle] = key;
                        else if (keys[event.handle] == key) keys[event.handle] = -1;
                    }
                    for (size_t voice = 0; voice < preview.voices(); ++voice) {
                        const auto& output = voltages[voice];
                        if (keys[voice] < 0) {
                            if (output.gate != 0.0f || output.velocity != 0.0f) {
                                throw std::runtime_error("Gate did not release");
                            }
                        } else if (output.gate != 10.0f || output.velocity <= 0.0f ||
                                   std::abs(output.pitch * 12.0f - (keys[voice] - 60)) > 1e-5f) {
                            throw std::runtime_error("Held note and CV disagree");
                        }
                    }
                }
                if (index != events.size()) throw std::runtime_error("Skipped a scheduled event");
                for (const auto& output : preview.step()) {
                    if (output.gate != 0.0f) throw std::runtime_error("Gate remained high after preview");
                }
                preview.reset();
                const auto& replay = preview.step();
                for (size_t voice = 0; voice < preview.voices(); ++voice) {
                    if (replay[voice].pitch != first[voice].pitch || replay[voice].gate != first[voice].gate ||
                        replay[voice].velocity != first[voice].velocity) {
                        throw std::runtime_error("Reset did not return to the first frame");
                    }
                }
                std::cout << neume::fixtureName(fixture) << " at " << rate << " Hz, "
                          << events.size() << " events\n";
            }
        }
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}

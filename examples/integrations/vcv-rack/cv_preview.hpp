#ifndef NEUME_RACK_CV_PREVIEW_HPP
#define NEUME_RACK_CV_PREVIEW_HPP

#include "../shared/preview.hpp"

namespace neume {

struct Voltages {
    float pitch = 0.0f;
    float gate = 0.0f;
    float velocity = 0.0f;
};

class CvPreview {
public:
    static constexpr size_t maxVoices = 4;

    explicit CvPreview(Preview data) : preview(std::move(data)) {
        if (preview.tracks.size() > maxVoices) throw std::runtime_error("At most four CV roles are supported");
        // Check the same prepared packets against the native renderer's
        // admission contract before publishing their CV projection.
        Playback admitted(preview);
    }

    void reset() noexcept {
        frame = 0;
        nextEvent = 0;
        notes.fill(-1);
        channels = {};
    }

    const std::array<Voltages, maxVoices>& step() noexcept {
        if (frame >= preview.frames) {
            for (auto& output : channels) {
                output.gate = 0.0f;
                output.velocity = 0.0f;
            }
            return channels;
        }
        while (nextEvent < preview.events.size() && preview.events[nextEvent].frame == frame) {
            const auto& event = preview.events[nextEvent++];
            const auto note = static_cast<int>(event.payload & 127);
            auto& lane = channels[event.handle];
            if (event.tag == NEUME_EVENT_NOTE_ON) {
                notes[event.handle] = note;
                lane.pitch = static_cast<float>(note - 60) / 12.0f;
                lane.gate = 10.0f;
                lane.velocity = static_cast<float>(event.payload >> 8) * (10.0f / 127.0f);
            } else if (notes[event.handle] == note) {
                notes[event.handle] = -1;
                lane.gate = 0.0f;
                lane.velocity = 0.0f;
            }
        }
        ++frame;
        return channels;
    }

    size_t voices() const noexcept { return preview.tracks.size(); }

private:
    const Preview preview;
    std::array<Voltages, maxVoices> channels{};
    std::array<int, maxVoices> notes{-1, -1, -1, -1};
    size_t nextEvent = 0;
    uint64_t frame = 0;
};

} // namespace neume

#endif

#ifndef NEUME_HOST_PREVIEW_HPP
#define NEUME_HOST_PREVIEW_HPP

#include "neume_render_batch.h"
#include "neume_sdk.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <filesystem>
#include <fstream>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace neume {

inline bool supportedRate(unsigned rate) noexcept {
    return rate == 44100 || rate == 48000;
}

enum class Fixture { cycleFlower, yamanInTeental };

inline const char* fixtureName(Fixture fixture) noexcept {
    return fixture == Fixture::cycleFlower ? "cycle-flower" : "yaman-in-teental";
}

struct Track {
    std::string preset;
    uint8_t channel;
};

struct Preview {
    unsigned sampleRate = 0;
    uint64_t frames = 0;
    const char* tuning = nullptr;
    std::vector<Track> tracks;
    std::vector<std::vector<uint8_t>> packets;
    std::vector<neume_render_event> events;

    static Preview read(std::istream& trackInput, std::istream& packetsInput, unsigned rate,
                        bool tuned = false) {
        if (!supportedRate(rate)) throw std::runtime_error("Choose 44.1 or 48 kHz");
        Preview preview;
        preview.sampleRate = rate;
        preview.tuning = tuned ? "sruti_22" : nullptr;
        std::array<char, 128> line{};
        if (!trackInput.getline(line.data(), line.size())) {
            throw std::runtime_error("Missing preview duration");
        }
        std::istringstream duration(line.data());
        std::string trailing;
        if (!(duration >> preview.frames) || duration >> trailing ||
            preview.frames == 0 || preview.frames > 2 * rate) {
            throw std::runtime_error("Invalid preview duration");
        }

        std::array<bool, 16> channels{};
        while (trackInput.peek() != std::char_traits<char>::eof()) {
            if (preview.tracks.size() == NEUME_SDK_MAX_TRACKS ||
                !trackInput.getline(line.data(), line.size())) {
                throw std::runtime_error("Too many preview tracks or an oversized row");
            }
            std::istringstream row(line.data());
            unsigned channel = 0;
            std::string preset;
            if (!(row >> channel >> preset) || row >> trailing || channel >= channels.size() ||
                channels[channel]) {
                throw std::runtime_error("Invalid preview track");
            }
            channels[channel] = true;
            preview.tracks.push_back({std::move(preset), static_cast<uint8_t>(channel)});
        }
        if (preview.tracks.empty()) throw std::runtime_error("The preview has no tracks");

        uint64_t covered = 0;
        uint32_t sequence = 0;
        while (packetsInput.peek() != std::char_traits<char>::eof()) {
            if (preview.packets.size() >= NEUME_SDK_MAX_QUEUED_EVENTS) {
                throw std::runtime_error("Too many render packets");
            }
            std::vector<uint8_t> packet(NEUME_RENDER_BATCH_HEADER_BYTES);
            readExact(packetsInput, packet.data(), packet.size());
            const auto count = neume_read_u16le(packet.data() + 20);
            if (count > NEUME_SDK_MAX_PACKET_EVENTS ||
                preview.events.size() + count > NEUME_SDK_MAX_QUEUED_EVENTS) {
                throw std::runtime_error("Too many render events");
            }
            const auto payload = static_cast<size_t>(count) * NEUME_RENDER_EVENT_BYTES;
            packet.resize(NEUME_RENDER_BATCH_HEADER_BYTES + payload);
            readExact(packetsInput, packet.data() + NEUME_RENDER_BATCH_HEADER_BYTES, payload);

            neume_render_batch_view view{};
            if (neume_render_batch_decode(packet.data(), packet.size(), NEUME_SDK_MAX_PACKET_EVENTS,
                                         static_cast<uint16_t>(preview.tracks.size()), &view)
                    != NEUME_RENDER_BATCH_OK
                || view.epoch != 1 || view.generation != 1 || view.start_frame != covered ||
                view.end_frame > preview.frames || view.sequence != sequence) {
                throw std::runtime_error("Invalid render packet or discontinuous coverage");
            }
            ++sequence;
            covered = view.end_frame;
            for (uint16_t index = 0; index < view.count; ++index) {
                neume_render_event event{};
                neume_render_batch_event_at(&view, index, &event);
                const bool note = (event.tag == NEUME_EVENT_NOTE_ON || event.tag == NEUME_EVENT_NOTE_OFF)
                    && event.channel == preview.tracks[event.handle].channel;
                if (!note && !(tuned && event.tag == NEUME_EVENT_PARAMETER)) {
                    throw std::runtime_error("A render event is outside the chosen preview profile");
                }
                preview.events.push_back(event);
            }
            preview.packets.push_back(std::move(packet));
        }
        if (covered != preview.frames || preview.events.empty()) {
            throw std::runtime_error("Render packets do not cover the complete preview");
        }
        return preview;
    }

    static Preview load(const std::filesystem::path& directory, Fixture fixture, unsigned rate,
                        bool tuned = false) {
        const auto name = std::string(fixtureName(fixture)) + "-" + std::to_string(rate)
            + (tuned ? "-tuned" : "");
        std::ifstream tracksFile(directory / (name + ".tracks"));
        std::ifstream packetsFile(directory / (name + ".neub"), std::ios::binary);
        if (!tracksFile || !packetsFile) throw std::runtime_error("Could not open the preview files");
        return read(tracksFile, packetsFile, rate, tuned);
    }

private:
    static void readExact(std::istream& stream, uint8_t* data, size_t size) {
        if (size && !stream.read(reinterpret_cast<char*>(data), static_cast<std::streamsize>(size))) {
            throw std::runtime_error("Truncated render packet");
        }
    }
};

class Playback {
public:
    explicit Playback(const Preview& preview)
        : sampleRate(preview.sampleRate), frames(preview.frames) {
        std::array<neume_track_config, NEUME_SDK_MAX_TRACKS> configs{};
        for (size_t index = 0; index < preview.tracks.size(); ++index) {
            const auto& track = preview.tracks[index];
            configs[index] = {track.preset.c_str(), track.channel};
        }
        neume_renderer* instance = nullptr;
        require(neume_renderer_create_tuned(sampleRate, NEUME_SDK_MAX_BLOCK_FRAMES, configs.data(),
                                            static_cast<uint16_t>(preview.tracks.size()), preview.tuning,
                                            1, 1, 0, &instance));
        renderer.reset(instance);
        for (const auto& packet : preview.packets) {
            require(neume_renderer_admit(renderer.get(), packet.data(), packet.size()));
        }
    }

    static void silence(float* left, float* right, size_t size) noexcept {
        std::fill_n(left, size, 0.0f);
        std::fill_n(right, size, 0.0f);
    }

    int32_t render(float* left, float* right, uint32_t size) noexcept {
        if (size == 0) return NEUME_OK;
        if (size > NEUME_SDK_MAX_BLOCK_FRAMES) {
            silence(left, right, size);
            return NEUME_WRONG_WINDOW;
        }
        const auto available = static_cast<uint32_t>(std::min<uint64_t>(size, frames - cursor));
        if (available < size) silence(left + available, right + available, size - available);
        if (available == 0) return NEUME_OK;
        const auto status = neume_renderer_render(renderer.get(), cursor, available, left, right);
        cursor += available;
        return status;
    }

    const unsigned sampleRate;
    const uint64_t frames;

private:
    static void require(int32_t status) {
        if (status != NEUME_OK) {
            throw std::runtime_error("Neume renderer returned status " + std::to_string(status));
        }
    }

    std::unique_ptr<neume_renderer, decltype(&neume_renderer_destroy)> renderer{
        nullptr, &neume_renderer_destroy};
    uint64_t cursor = 0;
};

// One publisher on the control side, one consumer on the audio side.
// Active and retired objects are reclaimed only off the audio thread.
template <class State>
class PreparedSlot {
public:
    PreparedSlot() = default;
    PreparedSlot(const PreparedSlot&) = delete;
    PreparedSlot& operator=(const PreparedSlot&) = delete;

    ~PreparedSlot() {
        delete next.load();
        delete retired.load();
        delete active;
    }

    void publish(std::unique_ptr<State> state) noexcept {
        delete retired.exchange(nullptr);
        delete next.exchange(state.release());
    }

    State* current() noexcept {
        if (retired.load() == nullptr) {
            if (auto* pending = next.exchange(nullptr)) {
                retired.store(std::exchange(active, pending));
            }
        }
        return active;
    }

private:
    static_assert(std::atomic<State*>::is_always_lock_free);
    std::atomic<State*> next{nullptr};
    std::atomic<State*> retired{nullptr};
    State* active = nullptr;
};

} // namespace neume

#endif

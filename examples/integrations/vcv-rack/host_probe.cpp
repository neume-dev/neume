// Drive Rack's real engine and stock modules without opening a sound device.
#include <asset.hpp>
#include <audio.hpp>
#include <context.hpp>
#include <engine/Engine.hpp>
#include <engine/Module.hpp>
#include <midi.hpp>
#include <plugin.hpp>
#include <settings.hpp>

#include <array>
#include <cmath>
#include <filesystem>
#include <iostream>
#include <memory>
#include <stdexcept>
#include <string_view>

namespace {

class MidiLoopback final : public rack::midi::Driver {
public:
    std::vector<int> getInputDeviceIds() override { return {0}; }
    std::string getInputDeviceName(int) override { return "Neume Rack"; }

    rack::midi::InputDevice* subscribeInput(int, rack::midi::Input* input) override {
        device.subscribe(input);
        return &device;
    }

    void unsubscribeInput(int, rack::midi::Input* input) override { device.unsubscribe(input); }

    void send(uint8_t channel, uint8_t note, uint8_t velocity) {
        rack::midi::Message message;
        message.setStatus(velocity ? 9 : 8);
        message.setChannel(channel);
        message.setNote(note);
        message.setValue(velocity);
        device.onMessage(message);
    }

private:
    rack::midi::InputDevice device;
};

struct JsonRelease {
    void operator()(json_t* value) const noexcept { json_decref(value); }
};
using Json = std::unique_ptr<json_t, JsonRelease>;

void require(bool state, const char* message) {
    if (!state) throw std::runtime_error(message);
}

void importPatch(rack::engine::Engine& engine, const std::filesystem::path& path,
                 const uint8_t* channels, size_t lanes, MidiLoopback& midi) {
    const auto filename = path.string();
    json_error_t error{};
    const Json patch(json_load_file(filename.c_str(), 0, &error));
    require(patch != nullptr, "Invalid stock patch JSON");
    engine.fromJson(patch.get());
    require(engine.getNumModules() == 3 + 3 * lanes && engine.getNumCables() == 2 + 5 * lanes,
            "Rack did not instantiate all stock modules and cables");
    for (size_t lane = 0; lane < lanes; ++lane) {
        const auto module = engine.getModule(10 + 3 * static_cast<int64_t>(lane));
        require(module != nullptr, "Missing stock MIDI-CV module");
        midi.send(channels[lane], 69, 96);
        engine.stepBlock(64);
        require(std::abs(module->outputs[0].getVoltage() - 0.75f) < 1e-6f
                && module->outputs[1].getVoltage() == 10.0f
                && std::abs(module->outputs[2].getVoltage() - (960.0f / 127.0f)) < 1e-5f,
                "Stock MIDI pitch, gate, or velocity disagrees");
        midi.send(channels[lane], 69, 0);
        engine.stepBlock(64);
        require(module->outputs[1].getVoltage() == 0.0f, "Stock MIDI gate did not release");
    }
    std::cout << path.filename().string() << ": " << lanes << " MIDI lanes and gates\n";
}

void nativePreview(rack::engine::Engine& engine, const char* fixture, unsigned rate,
                   size_t voices, int expectedActive) {
    const std::string text = std::string(R"({"modules":[{"id":1,"plugin":"Neume","model":"ScoreCv","data":{"version":1,"fixture":")")
        + fixture + R"("}},{"id":2,"plugin":"Fundamental","model":"VCA-1"}],
        "cables":[{"outputModuleId":1,"outputId":1,"inputModuleId":2,"inputId":0}]})";
    const Json patch(json_loads(text.c_str(), 0, nullptr));
    require(patch != nullptr, "Could not prepare the Rack probe patch");
    engine.setSampleRate(static_cast<float>(rate));
    engine.fromJson(patch.get());
    auto* module = engine.getModule(1);
    require(module != nullptr, "Rack did not load the Neume module");
    engine.stepBlock(1);
    require(module->outputs[1].getChannels() == static_cast<int>(voices), "Unexpected native Rack polyphony");
    if (expectedActive >= 0) {
        require(module->outputs[1].getVoltage(expectedActive) == 10.0f,
                "The native Rack role did not start at frame zero");
    }
    engine.stepBlock(2 * static_cast<int>(rate));
    for (size_t role = 0; role < voices; ++role) {
        require(module->outputs[1].getVoltage(static_cast<int>(role)) == 0.0f,
                "A native Rack gate remained on at end of preview");
    }
    const Json saved(engine.moduleToJson(module));
    const auto* data = json_object_get(saved.get(), "data");
    const auto* savedFixture = json_string_value(json_object_get(data, "fixture"));
    require(savedFixture && std::string_view(savedFixture) == fixture, "Fixture ID did not survive Rack state save");
    std::cout << "Score CV: " << fixture << " at " << rate << " Hz\n";
}

} // namespace

int main(int argc, const char** argv) {
    if (argc != 4) {
        std::cerr << "usage: neume_rack_host_probe HOST_RESOURCES TEMP_USER_DIR STOCK_PATCH_DIR\n";
        return 2;
    }
    try {
        rack::settings::headless = true;
        rack::asset::systemDir = argv[1];
        rack::asset::userDir = argv[2];
        rack::audio::init();
        rack::midi::init();
        auto* midi = new MidiLoopback;
        rack::midi::addDriver(1, midi);
        rack::plugin::init();
        {
            rack::Context context;
            rack::contextSet(&context);
            context.engine = new rack::engine::Engine;
            const auto directory = std::filesystem::path(argv[3]);
            const std::array<uint8_t, 4> cycle{0, 2, 4, 5};
            const std::array<uint8_t, 3> yaman{0, 2, 9};
            importPatch(*context.engine, directory / "cycle-flower.vcv", cycle.data(), cycle.size(), *midi);
            importPatch(*context.engine, directory / "yaman-in-teental.vcv", yaman.data(), yaman.size(), *midi);
            for (const unsigned rate : {44100, 48000}) {
                nativePreview(*context.engine, "cycle-flower", rate, 4, 0);
                nativePreview(*context.engine, "yaman-in-teental", rate, 3, -1);
            }
        }
        rack::contextSet(nullptr);
        rack::plugin::destroy();
        rack::midi::destroy();
        rack::audio::destroy();
    } catch (const std::exception& error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}

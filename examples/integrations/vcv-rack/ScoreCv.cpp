#include <rack.hpp>

#include "cv_preview.hpp"

using namespace rack;

Plugin* pluginInstance;

namespace {

struct ScorePlans {
    ScorePlans(const std::filesystem::path& directory, neume::Fixture fixture)
        : rate44100(neume::Preview::load(directory, fixture, 44100)),
          rate48000(neume::Preview::load(directory, fixture, 48000)) {}

    neume::CvPreview rate44100;
    neume::CvPreview rate48000;
};

struct ScoreCv : Module {
    enum InputId { resetInput, inputsCount };
    enum OutputId { pitchOutput, gateOutput, velocityOutput, outputsCount };

    ScoreCv() {
        config(0, inputsCount, outputsCount, 0);
        configInput(resetInput, "Restart prepared preview");
        configOutput(pitchOutput, "Role pitch (V/octave)");
        configOutput(gateOutput, "Role gate");
        configOutput(velocityOutput, "Role velocity");
        prepare(neume::Fixture::cycleFlower);
    }

    void prepare(neume::Fixture score) {
        try {
            const auto directory = asset::plugin(pluginInstance, "fixtures");
            prepared.publish(std::make_unique<ScorePlans>(directory, score));
            selected = score;
        } catch (const std::exception& error) {
            WARN("Could not prepare Neume score: %s", error.what());
        }
    }

    void process(const ProcessArgs& args) override {
        auto* plans = prepared.current();
        auto* lane = plans && args.sampleRate == 44100.f ? &plans->rate44100 :
                     plans && args.sampleRate == 48000.f ? &plans->rate48000 : nullptr;
        const auto restart = reset.process(inputs[resetInput].getVoltage(), 0.1f, 2.0f);
        if (!lane) {
            for (auto& output : outputs) {
                output.setVoltage(0.0f);
                output.setChannels(1);
            }
            active = nullptr;
            return;
        }
        if (lane != active || restart || args.frame != lastFrame + 1) {
            active = lane;
            lane->reset();
        }
        lastFrame = args.frame;
        const auto& voltages = lane->step();
        const auto voices = static_cast<int>(lane->voices());
        for (int channel = 0; channel < voices; ++channel) {
            const auto& voltage = voltages[static_cast<size_t>(channel)];
            outputs[pitchOutput].setVoltage(voltage.pitch, channel);
            outputs[gateOutput].setVoltage(voltage.gate, channel);
            outputs[velocityOutput].setVoltage(voltage.velocity, channel);
        }
        for (auto& output : outputs) output.setChannels(voices);
    }

    json_t* dataToJson() override {
        auto* data = json_object();
        json_object_set_new(data, "version", json_integer(1));
        json_object_set_new(data, "fixture", json_string(neume::fixtureName(selected)));
        return data;
    }

    void dataFromJson(json_t* data) override {
        if (json_integer_value(json_object_get(data, "version")) != 1) return;
        const auto* fixture = json_string_value(json_object_get(data, "fixture"));
        if (!fixture) return;
        for (const auto score : {neume::Fixture::cycleFlower, neume::Fixture::yamanInTeental}) {
            if (std::string_view(fixture) == neume::fixtureName(score)) prepare(score);
        }
    }

    neume::Fixture selected = neume::Fixture::cycleFlower;

private:
    neume::PreparedSlot<ScorePlans> prepared;
    neume::CvPreview* active = nullptr;
    dsp::SchmittTrigger reset;
    int64_t lastFrame = 0;
};

struct ScorePanel : widget::Widget {
    void draw(const DrawArgs& args) override {
        nvgBeginPath(args.vg);
        nvgRect(args.vg, 0, 0, box.size.x, box.size.y);
        nvgFillColor(args.vg, nvgRGB(28, 36, 42));
        nvgFill(args.vg);

        nvgFontFaceId(args.vg, APP->window->uiFont->handle);
        nvgTextAlign(args.vg, NVG_ALIGN_CENTER | NVG_ALIGN_MIDDLE);
        nvgFontSize(args.vg, 16.f);
        nvgFillColor(args.vg, nvgRGB(228, 238, 236));
        nvgText(args.vg, 52.5f, 31.f, "Score CV", nullptr);
        nvgFontSize(args.vg, 11.f);
        nvgFillColor(args.vg, nvgRGB(130, 187, 177));
        for (const auto& label : std::array<std::pair<const char*, float>, 4>{
            {{"Reset", 62.f}, {"Pitch", 154.f}, {"Gate", 216.f}, {"Velocity", 278.f}}
        }) {
            nvgText(args.vg, 52.5f, label.second, label.first, nullptr);
        }
        nvgText(args.vg, 52.5f, 352.f, "Neume", nullptr);
    }
};

struct ScoreWidget : ModuleWidget {
    explicit ScoreWidget(ScoreCv* score) {
        setModule(score);
        box.size = Vec(7 * RACK_GRID_WIDTH, RACK_GRID_HEIGHT);
        auto* panel = new ScorePanel;
        panel->box.size = box.size;
        setPanel(panel);
        addInput(createInputCentered<ThemedPJ301MPort>(Vec(52.5f, 85.f), score, ScoreCv::resetInput));
        addOutput(createOutputCentered<ThemedPJ301MPort>(Vec(52.5f, 175.f), score, ScoreCv::pitchOutput));
        addOutput(createOutputCentered<ThemedPJ301MPort>(Vec(52.5f, 237.f), score, ScoreCv::gateOutput));
        addOutput(createOutputCentered<ThemedPJ301MPort>(Vec(52.5f, 299.f), score, ScoreCv::velocityOutput));
    }

    void appendContextMenu(ui::Menu* menu) override {
        auto* score = getModule<ScoreCv>();
        if (!score) return;
        menu->addChild(new ui::MenuSeparator);
        menu->addChild(createMenuLabel("Prepared preview"));
        for (const auto fixture : {neume::Fixture::cycleFlower, neume::Fixture::yamanInTeental}) {
            const auto* label = fixture == neume::Fixture::cycleFlower ? "Cycle Flower" : "Yaman in Teental";
            menu->addChild(createCheckMenuItem(label, "",
                [score, fixture] { return score->selected == fixture; },
                [score, fixture] { score->prepare(fixture); }));
        }
    }
};

} // namespace

void init(Plugin* plugin) {
    pluginInstance = plugin;
    plugin->addModel(createModel<ScoreCv, ScoreWidget>("ScoreCv"));
}

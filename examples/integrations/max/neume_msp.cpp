#include <ext.h>
#include <ext_obex.h>
#include <z_dsp.h>

#include "../shared/preview.hpp"

namespace {

struct PlaybackState {
    neume::PreparedSlot<neume::Playback> slot;
    std::array<float, NEUME_SDK_MAX_BLOCK_FRAMES> left{};
    std::array<float, NEUME_SDK_MAX_BLOCK_FRAMES> right{};
    std::atomic<int32_t> status{NEUME_OK};
    std::atomic<unsigned> sampleRate{0};
};

struct External {
    t_pxobject box;
    PlaybackState* state;
};

t_class* externalClass = nullptr;

void perform(External* object, t_object*, double**, long, double** outputs, long outputCount,
             long frames, long, void*) noexcept {
    if (frames <= 0 || outputCount != 2) return;
    auto& state = *object->state;
    auto* playback = state.slot.current();
    if (frames > NEUME_SDK_MAX_BLOCK_FRAMES || !playback || playback->sampleRate != state.sampleRate.load()) {
        std::fill_n(outputs[0], frames, 0.0);
        std::fill_n(outputs[1], frames, 0.0);
        state.status.store(NEUME_WRONG_WINDOW, std::memory_order_relaxed);
        return;
    }
    const auto status = playback->render(state.left.data(), state.right.data(), static_cast<uint32_t>(frames));
    std::copy_n(state.left.data(), frames, outputs[0]);
    std::copy_n(state.right.data(), frames, outputs[1]);
    state.status.store(status, std::memory_order_relaxed);
}

void dsp(External* object, t_object* chain, short*, double rate, long, long) noexcept {
    object->state->sampleRate.store(rate == 44100.0 || rate == 48000.0 ? static_cast<unsigned>(rate) : 0);
    object_method(chain, gensym("dsp_add64"), object, perform, 0, nullptr);
}

void load(External* object, t_symbol*, long count, t_atom* atoms) {
    if (count != 3 || atom_gettype(atoms) != A_SYM ||
        atom_gettype(atoms + 1) != A_SYM || atom_gettype(atoms + 2) != A_LONG) {
        object_error(reinterpret_cast<t_object*>(object), "Use read DIRECTORY cycle-flower 48000");
        return;
    }
    const std::string name = atom_getsym(atoms + 1)->s_name;
    const auto rate = atom_getlong(atoms + 2);
    try {
        neume::Fixture fixture;
        if (name == "cycle-flower") {
            fixture = neume::Fixture::cycleFlower;
        } else if (name == "yaman-in-teental") {
            fixture = neume::Fixture::yamanInTeental;
        } else {
            throw std::runtime_error("Choose cycle-flower or yaman-in-teental");
        }
        if (rate != 44100 && rate != 48000) throw std::runtime_error("Choose 44.1 or 48 kHz");
        const auto preview = neume::Preview::load(atom_getsym(atoms)->s_name, fixture,
                                                  static_cast<unsigned>(rate),
                                                  fixture == neume::Fixture::yamanInTeental);
        object->state->slot.publish(std::make_unique<neume::Playback>(preview));
        object_post(reinterpret_cast<t_object*>(object), "Prepared %s at %ld Hz",
                    name.c_str(), static_cast<long>(rate));
    } catch (const std::exception& error) {
        object_error(reinterpret_cast<t_object*>(object), "%s", error.what());
    }
}

void read(External* object, t_symbol* message, long count, t_atom* atoms) {
    defer_low(object, reinterpret_cast<method>(load), message,
              static_cast<short>(std::min(count, 4L)), atoms);
}

void status(External* object) {
    object_post(reinterpret_cast<t_object*>(object), "Neume render status %d",
                object->state->status.load(std::memory_order_relaxed));
}

void destroy(External* object) {
    dsp_free(&object->box);
    delete object->state;
}

void* create() {
    auto* object = static_cast<External*>(object_alloc(externalClass));
    if (!object) return nullptr;
    object->state = nullptr;
    dsp_setup(&object->box, 0);
    try {
        object->state = new PlaybackState;
    } catch (const std::bad_alloc&) {
        object_free(object);
        return nullptr;
    }
    outlet_new(object, "signal");
    outlet_new(object, "signal");
    return object;
}

} // namespace

extern "C" C74_EXPORT void ext_main(void*) {
    externalClass = class_new("neume.preview~", reinterpret_cast<method>(create),
                             reinterpret_cast<method>(destroy), sizeof(External), nullptr, 0);
    class_addmethod(externalClass, reinterpret_cast<method>(dsp), "dsp64", A_CANT, 0);
    class_addmethod(externalClass, reinterpret_cast<method>(read), "read", A_GIMME, 0);
    class_addmethod(externalClass, reinterpret_cast<method>(status), "status", 0);
    class_dspinit(externalClass);
    class_register(CLASS_BOX, externalClass);
}

//! Counting-allocator proof for RT-04. Once a [`Voice`] is warmed up,
//! rendering every engine kind and switching the active kind on
//! note-on performs no heap allocation. This pins the two RT-04
//! guarantees together: `PatchParams` is copied (never cloned) onto
//! the voice, and every engine is preallocated in `Voice::new` (no
//! `Box::new` on note-on).
//!
//! The wavetable and sample engines clone their table / clip out of the
//! registry on note-on; that registry copy is a separate concern from
//! RT-04 (which removes the patch `String` clone and the per-kind
//! engine box), so those two kinds are re-triggered only during warm-up.
//! Their per-block render path is still measured for zero allocation.

// A global allocator hook is inherently `unsafe`; the crate otherwise
// denies unsafe code, so this test opts back in for its allocator shim.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use neume_synth::patch::{Patch, PatchParams, VoiceKindTag};
use neume_synth::sample::SampleRegistry;
use neume_synth::wavetable::WavetableRegistry;
use neume_synth::{Voice, presets};

/// A pass-through allocator that counts allocations and reallocations
/// while `COUNTING` is armed. Deallocations are not counted (freeing is
/// not the allocation the test forbids).
struct Counting;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static COUNTING: AtomicBool = AtomicBool::new(false);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::SeqCst) {
            ALLOCS.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: forwarding the same layout to the system allocator.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: forwarding the same pointer / layout back.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(Ordering::SeqCst) {
            ALLOCS.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: forwarding the original pointer / layout and new size.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// One `note_on` per kind plus a render, so any first-touch allocation
/// (registry table / clip clone, lazy buffer growth) happens before the
/// measured window.
fn warm_up(
    voice: &mut Voice,
    out: &mut [f32],
    frames: usize,
    kinds: &[(VoiceKindTag, u8, Patch)],
    wavetables: &WavetableRegistry,
    samples: &SampleRegistry,
) {
    for (_, note, patch) in kinds {
        voice.note_on(0, *note, 100, patch, 0, wavetables, samples);
        out.fill(0.0);
        voice.process_block(out, frames, 0.0, 0.0, 1.0, 0.0);
    }
}

#[test]
fn playing_every_kind_after_warm_up_does_not_allocate() {
    let sr = 48_000.0;
    let frames = 256usize;

    let wavetables = WavetableRegistry::default_set();
    let samples = SampleRegistry::default_set();

    // Resolve every kind's patch up front (lookup allocates the name
    // `String`), so the measured window never touches the preset table.
    let sample_patch = Patch {
        name: "sample_probe".to_string(),
        params: PatchParams {
            voice_kind: VoiceKindTag::Sample,
            sample_clip_id: 0,
            ..PatchParams::default()
        },
    };
    let kinds: Vec<(VoiceKindTag, u8, Patch)> = vec![
        (
            VoiceKindTag::Subtractive,
            60,
            presets::lookup("default").expect("default preset"),
        ),
        (
            VoiceKindTag::Wavetable,
            62,
            presets::lookup("morph_pad").expect("morph_pad preset"),
        ),
        (VoiceKindTag::Sample, 64, sample_patch),
        (
            VoiceKindTag::Fm,
            65,
            presets::lookup("fm_epiano").expect("fm_epiano preset"),
        ),
        (
            VoiceKindTag::Drum,
            36,
            presets::lookup("kick909_bus").expect("kick909_bus preset"),
        ),
    ];

    let mut voice = Voice::new(sr);
    let mut out = vec![0.0f32; frames * 2];

    warm_up(&mut voice, &mut out, frames, &kinds, &wavetables, &samples);

    // Measured window 1: steady-state render of every engine kind. The
    // per-block path copies `PatchParams` (a `Copy` value) and touches
    // no heap for any of the five engines. The `note_on` that selects
    // the kind is left outside the counting window because the wavetable
    // and sample engines clone their registry entry there (out of RT-04
    // scope); only the block render is measured.
    let mut render_allocs = 0usize;
    for (_, note, patch) in &kinds {
        voice.note_on(0, *note, 100, patch, 1, &wavetables, &samples);
        ALLOCS.store(0, Ordering::SeqCst);
        COUNTING.store(true, Ordering::SeqCst);
        for _ in 0..8 {
            out.fill(0.0);
            voice.process_block(&mut out, frames, 0.0, 0.1, 1.0, 0.0);
        }
        COUNTING.store(false, Ordering::SeqCst);
        render_allocs += ALLOCS.load(Ordering::SeqCst);
    }

    // Wavetable / sample note_on clone their registry entry (out of RT-04
    // scope), so the kind-switch allocation check covers the three kinds
    // whose note_on RT-04 makes allocation-free: subtractive, fm, drum.
    let switch_kinds: Vec<&(VoiceKindTag, u8, Patch)> = kinds
        .iter()
        .filter(|(k, _, _)| {
            matches!(
                k,
                VoiceKindTag::Subtractive | VoiceKindTag::Fm | VoiceKindTag::Drum
            )
        })
        .collect();

    // Measured window 2: repeatedly switch the active engine kind on
    // note-on. RT-04 preallocates every engine, so no `Box::new` runs,
    // and `PatchParams` copies in with no `String` clone.
    ALLOCS.store(0, Ordering::SeqCst);
    COUNTING.store(true, Ordering::SeqCst);
    for round in 0..16u64 {
        for (_, note, patch) in &switch_kinds {
            voice.note_on(0, *note, 100, patch, 2 + round, &wavetables, &samples);
            out.fill(0.0);
            voice.process_block(&mut out, frames, 0.0, 0.0, 1.0, 0.0);
        }
    }
    COUNTING.store(false, Ordering::SeqCst);
    let switch_allocs = ALLOCS.load(Ordering::SeqCst);

    assert_eq!(
        render_allocs, 0,
        "steady-state render across all five kinds allocated {render_allocs} times"
    );
    assert_eq!(
        switch_allocs, 0,
        "engine-kind switch on note-on allocated {switch_allocs} times"
    );
}

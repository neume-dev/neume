//! Deterministic allocation, capacity, and overload invariants.
//!
//! These checks intentionally contain no wall-clock assertions. Run timing
//! classes separately through `performance_regression.rs`.

// A global allocator hook is inherently unsafe. This test opts in only for
// the pass-through counting shim below.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use neume_engine::mix_topology::{
    GroupControls, GroupMembership, PreparedGroupTopology, TrackGroupState,
};
use neume_engine::{Destination, DispatchedEvent, SchedEvent, Transport};
use neume_live::{LiveRevisionClassification, LiveRevisionTiming};
use neume_package::{
    PackageContract, PackageDefinition, PackageId, PackageRegistry, PackageVersion, RegistryId,
};
use neume_rt::Engine;
use neume_synth::DefaultSynth;

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: u32 = 256;

struct CountingAllocator;

static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static REALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Each operation delegates to the process System allocator with the
// original layout and pointer. The counters are observational only.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if MEASURING.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        // SAFETY: Delegating the unchanged allocation request is valid.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if MEASURING.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        // SAFETY: Delegating the unchanged allocation request is valid.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: The pointer and layout came from the delegated allocator.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if MEASURING.load(Ordering::Relaxed) {
            REALLOCATIONS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size, Ordering::Relaxed);
        }
        // SAFETY: The pointer, old layout, and requested size are forwarded
        // unchanged to the allocator that created the pointer.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AllocationSnapshot {
    allocations: usize,
    reallocations: usize,
    allocated_bytes: usize,
}

fn allocations_during(workload: impl FnOnce()) -> AllocationSnapshot {
    ALLOCATIONS.store(0, Ordering::Relaxed);
    REALLOCATIONS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    MEASURING.store(true, Ordering::SeqCst);
    workload();
    MEASURING.store(false, Ordering::SeqCst);
    AllocationSnapshot {
        allocations: ALLOCATIONS.load(Ordering::Relaxed),
        reallocations: REALLOCATIONS.load(Ordering::Relaxed),
        allocated_bytes: ALLOCATED_BYTES.load(Ordering::Relaxed),
    }
}

fn package_fixture() -> (neume_package::RegistrySnapshot, Vec<PackageId>) {
    let mut registry =
        PackageRegistry::new(RegistryId::new("invariants.registry").expect("valid registry id"));
    let mut ids = Vec::with_capacity(128);
    for index in 0..128 {
        let id = PackageId::new(format!("org.neume.invariant-{index}")).unwrap();
        registry
            .register(PackageDefinition::new(PackageContract::new(
                id.clone(),
                PackageVersion::new(1, 0, 0),
                "allocation invariant fixture",
            )))
            .unwrap();
        ids.push(id);
    }
    (registry.snapshot(), ids)
}

fn note_on(key: u8) -> SchedEvent {
    SchedEvent::NoteOn {
        channel: 0,
        key,
        velocity: 72,
        destination: Destination::EMPTY,
    }
}

fn note_off(key: u8) -> SchedEvent {
    SchedEvent::NoteOff {
        channel: 0,
        key,
        velocity: 0,
        destination: Destination::EMPTY,
    }
}

fn route_synth_event(synth: &mut DefaultSynth, event: &DispatchedEvent) {
    match &event.event {
        SchedEvent::NoteOn {
            channel,
            key,
            velocity,
            ..
        } => synth.note_on(*channel, *key, *velocity, event.frame_offset),
        SchedEvent::NoteOff { channel, key, .. } => {
            synth.note_off(*channel, *key, event.frame_offset);
        }
        _ => {}
    }
}

fn check_group_control_allocation() {
    let tracks = ["lead", "pad"];
    let bus_members = ["lead".to_owned()];
    let vca_members = ["bus".to_owned(), "pad".to_owned()];
    let groups = [
        GroupMembership {
            name: "bus",
            members: &bus_members,
            submix: true,
        },
        GroupMembership {
            name: "vca",
            members: &vca_members,
            submix: false,
        },
    ];
    let topology = PreparedGroupTopology::prepare(&tracks.into_iter(), &groups.into_iter())
        .expect("valid group names");
    let mut state = vec![TrackGroupState::default(); tracks.len()];
    let mut controls = [GroupControls::default(); 2];

    let group_control_allocations = allocations_during(|| {
        for block in 0..256_u16 {
            controls[0].mute = block.is_multiple_of(2);
            controls[1].volume_db = -f32::from(block) / 16.0;
            controls[1].pan = f32::from(block) / 256.0;
            controls[1].solo = block.is_multiple_of(3);
            topology.apply_controls(|index| controls[index], &mut state);
            std::hint::black_box(&state);
        }
    });
    assert_eq!(
        group_control_allocations,
        AllocationSnapshot {
            allocations: 0,
            reallocations: 0,
            allocated_bytes: 0,
        },
        "prepared group control changes must not allocate"
    );
}

#[test]
fn realtime_workloads_preserve_allocation_and_capacity_contracts() {
    check_group_control_allocation();
    let (registry, package_ids) = package_fixture();
    let resolution_allocations = allocations_during(|| {
        for id in &package_ids {
            assert!(registry.package(id).is_some());
        }
    });
    assert_eq!(
        resolution_allocations,
        AllocationSnapshot {
            allocations: 0,
            reallocations: 0,
            allocated_bytes: 0,
        },
        "exact immutable package lookups must not allocate"
    );

    let revision_timing = LiveRevisionTiming::begin();
    assert!(revision_timing.record_parse_complete_at(std::time::Duration::from_nanos(1)));
    assert!(revision_timing.record_schedule_complete_at(std::time::Duration::from_nanos(2)));
    assert!(revision_timing.record_delta_prepared_at(std::time::Duration::from_nanos(3)));
    assert!(revision_timing.record_admitted_at(
        LiveRevisionClassification::Sparse,
        std::time::Duration::from_nanos(4),
    ));
    let callback_evidence_allocations = allocations_during(|| {
        assert!(revision_timing.record_boundary_committed_at(std::time::Duration::from_nanos(5)));
    });
    assert_eq!(
        callback_evidence_allocations,
        AllocationSnapshot {
            allocations: 0,
            reallocations: 0,
            allocated_bytes: 0,
        },
        "recording an audio-boundary commit must not allocate"
    );

    let transport = Transport::new();
    transport.set_sample_rate(SAMPLE_RATE);
    transport.play();
    let engine = Engine::new(transport.clone());
    let required_capacity = engine.dispatch_buffer_capacity();
    let mut dispatch = Vec::<DispatchedEvent>::with_capacity(required_capacity);
    let dispatch_capacity = dispatch.capacity();
    let mut synth = DefaultSynth::new(SAMPLE_RATE as f32);
    let mut output = vec![0.0_f32; BLOCK_FRAMES as usize * 2];

    for key in 48..60 {
        synth.note_on(0, key, 70, 0);
    }
    synth.render_block(&mut output, BLOCK_FRAMES);
    let warmed_synth_allocations = allocations_during(|| {
        synth.render_block(&mut output, BLOCK_FRAMES);
    });
    assert_eq!(
        warmed_synth_allocations,
        AllocationSnapshot {
            allocations: 0,
            reallocations: 0,
            allocated_bytes: 0,
        },
        "a warmed synth block must not allocate"
    );

    // Touch the bounded channel, scheduler insertion, dispatch, and click
    // boundary before measuring the sustained callback-shaped workload.
    engine.schedule(transport.tick(), note_on(60));
    let (warm_start, warm_end) = transport.advance(BLOCK_FRAMES);
    engine.pump_block_window_into(warm_start, warm_end, BLOCK_FRAMES, &mut dispatch);
    for event in &dispatch {
        route_synth_event(&mut synth, event);
    }
    synth.render_block(&mut output, BLOCK_FRAMES);

    let sustained_allocations = allocations_during(|| {
        for block in 0..4_096_u32 {
            if block.is_multiple_of(16) {
                let key = 60 + u8::try_from((block / 16) % 12).unwrap();
                engine.schedule(transport.tick(), note_on(key));
            }
            if block % 16 == 8 {
                let key = 60 + u8::try_from((block / 16) % 12).unwrap();
                engine.schedule(transport.tick(), note_off(key));
            }
            let (start, end) = transport.advance(BLOCK_FRAMES);
            engine.pump_block_window_into(start, end, BLOCK_FRAMES, &mut dispatch);
            for event in &dispatch {
                route_synth_event(&mut synth, event);
            }
            synth.render_block(&mut output, BLOCK_FRAMES);
        }
    });
    assert_eq!(
        sustained_allocations,
        AllocationSnapshot {
            allocations: 0,
            reallocations: 0,
            allocated_bytes: 0,
        },
        "the sustained mixed scheduler and synth workload must not allocate"
    );
    assert_eq!(
        dispatch.capacity(),
        dispatch_capacity,
        "audio-owned dispatch storage must retain its fixed capacity"
    );
    assert_eq!(dispatch_capacity, required_capacity);
    assert_eq!(
        engine.dropped_schedule_events(),
        0,
        "a workload inside fixed capacities must not drop events"
    );

    let overload_transport = Transport::new();
    let overload = Engine::new(overload_transport);
    for key in 0..=overload.schedule_feed_capacity() {
        overload.schedule(0, note_on(u8::try_from(key % 128).unwrap()));
    }
    assert!(
        overload.dropped_schedule_events() > 0,
        "bounded overload must increment drop telemetry"
    );
    assert_eq!(
        overload.schedule_feed_capacity(),
        16_384,
        "the bounded schedule feed must not silently grow"
    );
}

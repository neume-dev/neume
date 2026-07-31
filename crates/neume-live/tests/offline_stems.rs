//! Offline stem capture acceptance tests.

use neume_core::{MidiEvent, Pattern};
use neume_live::runtime::{render_offline, render_offline_with_stems};
use neume_live::{
    ArrangementSection, Clip, LivePlugins, RuntimeError, RuntimeOptions, Session, StemDestination,
    StemError, StemRecombinationLimit, StemRecombinationRole, StemRequest, StemSelection,
    StemSource, StemStage, Track,
};

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: u32 = 512;

fn audible_session() -> Session {
    let mut session = Session::new("offline stems");
    session.add_scene("main");
    let mut track = Track::midi("pulse", 1);
    track.output = "synth:pluck".to_owned().into();
    track.midi_channel = 0;
    track.volume_db = -9.0;
    track.set_clip(
        0,
        Clip::Midi {
            name: "pulse".into(),
            pattern: Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "pulse"),
            loop_ticks: Some(960),
        },
    );
    session.add_track(track);
    session.arrangement.push(ArrangementSection {
        name: "main".into(),
        start_bar: 0,
        end_bar: 1,
        scene_index: 0,
        strategy: String::new(),
        scene_tag: String::new(),
        intensity: None,
        click: None,
    });
    session
}

fn options() -> RuntimeOptions {
    RuntimeOptions {
        initial_bpm: 120.0,
        auto_start_arrangement: true,
        ..RuntimeOptions::default()
    }
}

fn plugins(session: &Session) -> LivePlugins {
    LivePlugins::empty_for(session.tracks.len())
}

#[test]
fn taps_off_preserves_the_legacy_master_byte_for_byte() {
    let session = audible_session();
    let legacy = render_offline(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        2_049,
    )
    .unwrap();
    let with_empty_selection = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        2_049,
        &StemSelection::default(),
    )
    .unwrap();
    assert_eq!(with_empty_selection.master, legacy);
    assert!(with_empty_selection.stems.is_empty());
}

#[test]
fn every_stem_is_aligned_and_selection_does_not_change_the_master() {
    let session = audible_session();
    let one = StemSelection::new([StemRequest::new(
        StemSource::Track {
            name: "pulse".into(),
        },
        StemStage::TrackPostEffectsPostFader,
    )]);
    let many = StemSelection::new([
        StemRequest::new(
            StemSource::Track {
                name: "pulse".into(),
            },
            StemStage::TrackPostEffectsPreFader,
        ),
        StemRequest::new(
            StemSource::Track {
                name: "pulse".into(),
            },
            StemStage::TrackPostEffectsPostFader,
        ),
        StemRequest::new(StemSource::Master, StemStage::MasterPreEffects),
        StemRequest::new(StemSource::Master, StemStage::MasterPostEffectsPreLimiter),
        StemRequest::new(StemSource::Master, StemStage::MasterPostLimiter),
        StemRequest::new(StemSource::Master, StemStage::MasterFinalOutput),
    ]);
    let total_frames = 1_153;
    let one_render = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        total_frames,
        &one,
    )
    .unwrap();
    let many_render = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        total_frames,
        &many,
    )
    .unwrap();

    assert_eq!(one_render.master, many_render.master);
    assert!(one_render.master.iter().any(|sample| *sample != 0.0));
    for render in [&one_render, &many_render] {
        assert_eq!(render.manifest.total_frames, total_frames);
        assert_eq!(render.manifest.start_frame, 0);
        assert_eq!(render.manifest.start_tick, 0);
        assert_eq!(render.manifest.transport_advances, 3);
        assert_eq!(render.manifest.rendered_blocks, 3);
        assert_eq!(render.manifest.mixer_traversals, 3);
        assert_eq!(render.master.len(), total_frames as usize * 2);
        assert!(
            render
                .stems
                .iter()
                .all(|stem| stem.samples.len() == render.master.len())
        );
    }
}

#[test]
fn request_order_and_duplicates_have_one_canonical_result() {
    let session = audible_session();
    let track = StemRequest::new(
        StemSource::Track {
            name: "pulse".into(),
        },
        StemStage::TrackPostEffectsPostFader,
    );
    let master = StemRequest::new(StemSource::Master, StemStage::MasterPreEffects);
    let a = StemSelection::new([master.clone(), track.clone(), master]);
    let b = StemSelection::new([
        track,
        StemRequest::new(StemSource::Master, StemStage::MasterPreEffects),
    ]);
    assert_eq!(a, b);

    let render_a = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        1_024,
        &a,
    )
    .unwrap();
    let render_b = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        1_024,
        &b,
    )
    .unwrap();
    assert_eq!(render_a, render_b);
    assert_eq!(
        render_a.manifest.to_canonical_json().unwrap(),
        render_b.manifest.to_canonical_json().unwrap()
    );
}

#[test]
fn canonical_contributions_recombine_only_to_the_pre_effects_boundary() {
    let session = audible_session();
    let mut requests = StemSelection::master_contributions(&session)
        .unwrap()
        .requests()
        .to_vec();
    requests.push(StemRequest::new(
        StemSource::Master,
        StemStage::MasterPreEffects,
    ));
    let render = render_offline_with_stems(
        session.clone(),
        plugins(&session),
        &options(),
        SAMPLE_RATE,
        BLOCK_FRAMES,
        1_537,
        &StemSelection::new(requests),
    )
    .unwrap();
    let master_index = render
        .manifest
        .stems
        .iter()
        .position(|entry| entry.stage == StemStage::MasterPreEffects)
        .unwrap();
    let master_pre_effects = &render.stems[master_index].samples;
    let mut contributions = render
        .manifest
        .stems
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match entry.recombination {
            StemRecombinationRole::Contribution {
                destination: StemDestination::MasterPreEffects,
                order,
            } => Some((order, &render.stems[index].samples)),
            _ => None,
        })
        .collect::<Vec<_>>();
    contributions.sort_by_key(|(order, _)| *order);
    let mut sum = vec![0.0_f32; master_pre_effects.len()];
    for (_, contribution) in contributions {
        for (sum, sample) in sum.iter_mut().zip(contribution) {
            *sum += *sample;
        }
    }
    assert!(
        sum.iter()
            .zip(master_pre_effects)
            .all(|(actual, expected)| {
                (actual - expected).abs() <= render.manifest.recombination.absolute_tolerance
            })
    );
    assert_eq!(
        render.manifest.recombination.limits,
        vec![
            StemRecombinationLimit::MasterEffectsMustRunOnceAfterSum,
            StemRecombinationLimit::MasterLimiterMustRunOnceAfterSum,
            StemRecombinationLimit::DiagnosticAndNestedTapsMayOverlap,
            StemRecombinationLimit::FinalOutputMayIncludeClickOverlay,
        ]
    );
}

#[test]
fn invalid_source_stage_and_vca_requests_fail_before_rendering() {
    let mut session = audible_session();
    session.groups.push(neume_live::session::Group::vca(
        "control",
        vec!["pulse".into()],
    ));
    let cases = [
        (
            StemSelection::new([StemRequest::new(
                StemSource::Master,
                StemStage::TrackPostEffectsPreFader,
            )]),
            "requires source kind",
        ),
        (
            StemSelection::new([StemRequest::new(
                StemSource::Track {
                    name: "missing".into(),
                },
                StemStage::TrackPostEffectsPreFader,
            )]),
            "unknown stem track",
        ),
        (
            StemSelection::new([StemRequest::new(
                StemSource::Group {
                    name: "control".into(),
                },
                StemStage::GroupPreFader,
            )]),
            "VCA group",
        ),
    ];
    for (selection, expected) in cases {
        let error = render_offline_with_stems(
            session.clone(),
            plugins(&session),
            &options(),
            SAMPLE_RATE,
            BLOCK_FRAMES,
            1_024,
            &selection,
        )
        .unwrap_err();
        assert!(matches!(error, RuntimeError::Stem(_)));
        assert!(error.to_string().contains(expected), "{error}");
    }
    assert!(matches!(
        render_offline_with_stems(
            session.clone(),
            plugins(&session),
            &options(),
            SAMPLE_RATE,
            BLOCK_FRAMES,
            1_024,
            &StemSelection::new([StemRequest::new(
                StemSource::Group {
                    name: "control".into()
                },
                StemStage::GroupPostFader,
            )]),
        ),
        Err(RuntimeError::Stem(StemError::VcaGroupHasNoBus { .. }))
    ));
}

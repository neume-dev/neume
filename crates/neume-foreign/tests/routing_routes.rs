//! Laws and rejection boundaries for capability-specific typed routing routes.

use neume_bus::{PortKind, TypedBus};
use neume_foreign::Language;
use neume_foreign::routes::{
    NeumeRoutingCodec, RoutingComplement, RoutingDocument, RoutingSemanticLens, RoutingTarget,
    ScoreRouteError, TidalRoutingCodec, TranslationPolicy, translate_routing,
};

fn neume_document() -> RoutingDocument {
    RoutingDocument::text(
        Language::Neume,
        "bus synth : synth 'default'\n@bpm 120\nvoice lead on synth = \"c4 e4\"\n",
        RoutingComplement::default(),
    )
}

fn tidal_document() -> RoutingDocument {
    RoutingDocument::text(
        Language::Tidal,
        "d1 $ fast 2 $ s \"bd sn\" # gain \"0.8\" # orbit \"2\"\n",
        RoutingComplement::default(),
    )
}

fn orbit_sink(orbit: u32) -> (String, TypedBus) {
    (
        format!("superdirt-orbit-{orbit}"),
        TypedBus::Sink {
            name: format!("superdirt:orbit:{orbit}"),
            kind: PortKind::Osc,
        },
    )
}

#[test]
fn neume_get_put_preserves_exact_source_and_typed_owner() {
    let codec = NeumeRoutingCodec;
    let original = neume_document();
    let projected = codec.project(&original).unwrap();
    assert_eq!(
        projected.focus.buses["synth"],
        TypedBus::Sink {
            name: "default".into(),
            kind: PortKind::Synth,
        }
    );
    assert_eq!(projected.focus.voice_routes["lead"], "synth");
    let restored = codec
        .put(&original, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projected);
}

#[test]
fn tidal_get_put_preserves_exact_source_and_complement() {
    let codec = TidalRoutingCodec;
    let original = tidal_document();
    let projected = codec.project(&original).unwrap();
    let (bus_id, bus) = orbit_sink(2);
    assert_eq!(projected.focus.buses[&bus_id], bus);
    assert_eq!(projected.focus.voice_routes["d1"], bus_id);
    let carrier = &projected.complement.tidal_connections[0];
    assert_eq!(carrier.mini_source, "bd sn");
    assert_eq!(
        carrier.controls.get("gain").map(String::as_str),
        Some("0.8")
    );
    assert!(!carrier.controls.contains_key("orbit"));
    assert_eq!(carrier.transforms.len(), 1);
    let restored = codec
        .put(&original, &projected, TranslationPolicy::default())
        .unwrap();
    assert_eq!(restored.source, original.source);
    assert_eq!(codec.project(&restored).unwrap(), projected);
}

#[test]
fn neume_put_get_put_put_and_native_edit_hold() {
    let codec = NeumeRoutingCodec;
    let original = neume_document();
    let mut replacement = codec.project(&original).unwrap();
    replacement.focus.buses.insert(
        "synth".into(),
        TypedBus::Sink {
            name: "warm_pad".into(),
            kind: PortKind::Synth,
        },
    );
    let once = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(codec.project(&once).unwrap().focus, replacement.focus);
    let twice = codec
        .put(&once, &replacement, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(once.source, direct.source);
    assert_eq!(twice.source, direct.source);

    let native_edit = RoutingDocument::text(
        Language::Neume,
        "bus synth : synth 'bright_lead'\nvoice lead on synth = \"c4\"\n",
        RoutingComplement::default(),
    );
    assert_eq!(
        codec.project(&native_edit).unwrap().focus.buses["synth"],
        TypedBus::Sink {
            name: "bright_lead".into(),
            kind: PortKind::Synth,
        }
    );
}

#[test]
fn tidal_put_get_put_put_and_native_edit_hold() {
    let codec = TidalRoutingCodec;
    let original = tidal_document();
    let mut replacement = codec.project(&original).unwrap();
    replacement.focus.buses.clear();
    let (bus_id, bus) = orbit_sink(5);
    replacement.focus.buses.insert(bus_id.clone(), bus);
    replacement
        .focus
        .voice_routes
        .insert("d1".into(), bus_id.clone());
    let once = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(codec.project(&once).unwrap().focus, replacement.focus);
    let twice = codec
        .put(&once, &replacement, TranslationPolicy::default())
        .unwrap();
    let direct = codec
        .put(&original, &replacement, TranslationPolicy::default())
        .unwrap();
    assert_eq!(once.source, direct.source);
    assert_eq!(twice.source, direct.source);

    let native_edit = RoutingDocument::text(
        Language::Tidal,
        "d1 $ s \"bd\" # orbit \"7\"\n",
        RoutingComplement::default(),
    );
    let (edited_id, edited_bus) = orbit_sink(7);
    assert_eq!(
        codec.project(&native_edit).unwrap().focus.buses[&edited_id],
        edited_bus
    );
}

#[test]
fn neume_projection_expression_is_rejected_without_loss() {
    let document = RoutingDocument::text(
        Language::Neume,
        "bus mixer = output |> reverb(decay=2.0)\n",
        RoutingComplement::default(),
    );
    assert!(matches!(
        NeumeRoutingCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}

#[test]
fn dynamic_tidal_orbit_is_rejected_without_loss() {
    let document = RoutingDocument::text(
        Language::Tidal,
        "d1 $ s \"bd sn\" # orbit \"0 1\"\n",
        RoutingComplement::default(),
    );
    assert!(matches!(
        TidalRoutingCodec.project(&document),
        Err(ScoreRouteError::UnsupportedSource { .. })
    ));
}

#[test]
fn repeated_constant_tidal_orbit_normalizes_without_semantic_loss() {
    let document = RoutingDocument::text(
        Language::Tidal,
        "d1 $ s \"bd sn\" # orbit \"3 3\"\n",
        RoutingComplement::default(),
    );
    let projection = TidalRoutingCodec.project(&document).unwrap();
    let (bus_id, bus) = orbit_sink(3);
    assert_eq!(projection.focus.buses[&bus_id], bus);
}

#[test]
fn ill_typed_bus_is_rejected() {
    let codec = NeumeRoutingCodec;
    let original = neume_document();
    let mut projection = codec.project(&original).unwrap();
    projection.focus.buses.insert(
        "synth".into(),
        TypedBus::Series {
            left: Box::new(TypedBus::Sink {
                name: "midi-source".into(),
                kind: PortKind::Midi,
            }),
            right: Box::new(TypedBus::Sink {
                name: "speakers".into(),
                kind: PortKind::Audio,
            }),
        },
    );
    assert!(matches!(
        codec.create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn tidal_requires_osc_sink_with_matching_endpoint_identity() {
    let codec = TidalRoutingCodec;
    let original = tidal_document();
    let mut projection = codec.project(&original).unwrap();
    projection.focus.buses.insert(
        "superdirt-orbit-2".into(),
        TypedBus::Sink {
            name: "audio:speakers".into(),
            kind: PortKind::Audio,
        },
    );
    assert!(matches!(
        codec.create(
            &projection.focus,
            projection.complement,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn cross_language_routing_rejects_inferred_carriers_both_ways() {
    assert!(matches!(
        translate_routing(
            &neume_document(),
            Language::Tidal,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
    assert!(matches!(
        translate_routing(
            &tidal_document(),
            Language::Neume,
            TranslationPolicy::default()
        ),
        Err(ScoreRouteError::UnsupportedFocus { .. })
    ));
}

#[test]
fn routing_rejects_binary_and_wrong_language_carriers() {
    let binary = RoutingDocument {
        language: Language::Neume,
        source: neume_foreign::routes::ScoreSource::binary([1, 2, 3]),
        complement: RoutingComplement::default(),
    };
    assert!(matches!(
        NeumeRoutingCodec.project(&binary),
        Err(ScoreRouteError::WrongCarrier { .. })
    ));
    let wrong = RoutingDocument::text(
        Language::Tidal,
        "d1 $ s \"bd\" # orbit \"1\"\n",
        RoutingComplement::default(),
    );
    assert!(matches!(
        NeumeRoutingCodec.project(&wrong),
        Err(ScoreRouteError::WrongLanguage { .. })
    ));
}

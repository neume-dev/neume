//! Executable contracts for the mdBook's Rust API examples.

const PROGRAM_SOURCE: &str = "\
@bpm 120
instrument drums = synth :basic
voice kick on drums = \"c4 ~ c4 ~\"
";

const GENERIC_PROFILE: &str = include_str!("../../neume-devices/tests/data/generic.toml");
const MODERN_PROFILE: &str = include_str!("../../neume-devices/tests/data/_modern_workflow.toml");
const DIGITAKT_PROFILE: &str = include_str!("../../neume-devices/tests/data/digitakt_ii.toml");

const INCLUDED_SNIPPETS: &[&str] = &[
    "parse_and_evaluate",
    "register_device",
    "program_olog",
    "query_olog",
    "composition_history",
    "render_to_midi",
    "recipe_bridge",
    "load_device_directory",
    "load_one_device",
    "compose_device_profiles",
    "universal_device_inquiry",
    "handler_composition",
    "compose_genres",
    "external_package",
    "serial_order_and_set",
    "serial_row_forms",
    "serial_relations",
    "serial_listening_study",
];

fn collect_markdown(root: &std::path::Path, output: &mut String) {
    let mut entries = std::fs::read_dir(root)
        .unwrap_or_else(|error| panic!("read {}: {error}", root.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_markdown(&path, output);
        } else if path.extension().and_then(|value| value.to_str()) == Some("md") {
            output.push_str(
                &std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("read {}: {error}", path.display())),
            );
        }
    }
}

#[test]
fn every_compiled_snippet_is_included_by_the_book() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(&workspace.join("book/src"), &mut markdown);
    for name in INCLUDED_SNIPPETS {
        let include = format!("neume-book-tests/tests/snippets.rs:{name}}}}}");
        assert!(
            markdown.contains(&include),
            "compiled snippet `{name}` is not included by the book"
        );
    }
}

mod parse_and_evaluate {
    // ANCHOR: parse_and_evaluate
    use std::path::Path;

    use neume_dsl::{parse, schedule};

    fn inspect_program(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let src = std::fs::read_to_string(path)?;
        let program = parse(&src)?;
        let schedule = schedule(&program)?;
        for (voice_name, pattern) in &schedule.voices {
            println!("{voice_name}: {} events", pattern.len());
        }
        Ok(())
    }
    // ANCHOR_END: parse_and_evaluate

    #[test]
    fn book_snippet_runs() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("example.neu");
        std::fs::write(&path, super::PROGRAM_SOURCE).unwrap();
        inspect_program(&path).unwrap();
    }
}

mod register_device {
    // ANCHOR: register_device
    use std::path::Path;

    use neume_devices::{DeviceRegistry, profile_from_toml};

    fn register_profile(
        path: &Path,
        name: &str,
    ) -> Result<DeviceRegistry, Box<dyn std::error::Error>> {
        let toml_text = std::fs::read_to_string(path)?;
        let profile = profile_from_toml(name, &toml_text)?;
        let mut registry = DeviceRegistry::new();
        registry.register(profile);
        Ok(registry)
    }
    // ANCHOR_END: register_device

    #[test]
    fn book_snippet_runs() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("generic.toml");
        std::fs::write(&path, super::GENERIC_PROFILE).unwrap();
        let registry = register_profile(&path, "generic").unwrap();
        assert!(registry.get("generic").is_some());
    }
}

mod program_olog {
    // ANCHOR: program_olog
    use std::path::Path;

    use neume_dsl::{denote::denote, parse};
    use neume_olog::{Olog, to_dot};

    fn render_program_olog(path: &Path) -> Result<Olog, Box<dyn std::error::Error>> {
        let src = std::fs::read_to_string(path)?;
        let program = parse(&src)?;
        let schema = denote(&program)?;
        let olog = Olog::from_schema(schema);
        println!("{}", to_dot(&olog));
        Ok(olog)
    }
    // ANCHOR_END: program_olog

    // ANCHOR: query_olog
    fn inspect_relationships(olog: &Olog, source: &str, target: &str) -> neume_olog::Result<()> {
        let slice = olog.rooted_at(source)?;
        let reachable = olog.has_directed_path(source, target);
        let path = olog.shortest_directed_path(source, target);
        println!(
            "{} concepts in slice; reachable={reachable}; path={path:?}",
            slice.concept_count()
        );
        Ok(())
    }
    // ANCHOR_END: query_olog

    #[test]
    fn book_snippets_run() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("example.neu");
        std::fs::write(&path, super::PROGRAM_SOURCE).unwrap();
        let olog = render_program_olog(&path).unwrap();
        let source = olog
            .concepts()
            .next()
            .expect("denotation has concepts")
            .id
            .as_str()
            .to_owned();
        inspect_relationships(&olog, &source, &source).unwrap();
    }
}

mod composition_history {
    // ANCHOR: composition_history
    use std::path::Path;

    use neume_history::History;

    fn initialise_history(path: &Path) -> neume_history::Result<History> {
        History::init(path)
    }
    // ANCHOR_END: composition_history

    #[test]
    fn book_snippet_runs() {
        let directory = tempfile::tempdir().unwrap();
        initialise_history(directory.path()).unwrap();
    }
}

mod render_to_midi {
    // ANCHOR: render_to_midi
    use std::path::Path;

    use neume_output::write_midi;

    fn export_voice(
        source_path: &Path,
        output_path: &Path,
        voice: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let src = std::fs::read_to_string(source_path)?;
        let program = neume_dsl::parse(&src)?;
        let schedule = neume_dsl::schedule(&program)?;
        let pattern = schedule
            .voices
            .get(voice)
            .ok_or_else(|| format!("unknown voice `{voice}`"))?;
        write_midi(
            pattern,
            output_path,
            schedule.bpm,
            schedule.ppq,
            voice,
            &[],
            None,
        )?;
        Ok(())
    }
    // ANCHOR_END: render_to_midi

    #[test]
    fn book_snippet_runs() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("example.neu");
        let output = directory.path().join("kick.mid");
        std::fs::write(&source, super::PROGRAM_SOURCE).unwrap();
        export_voice(&source, &output, "kick").unwrap();
        assert!(output.metadata().unwrap().len() > 0);
    }
}

mod recipe_bridge {
    // ANCHOR: recipe_bridge
    use std::sync::Arc;

    use neume_recipe::{BridgeError, BridgeRegistry, RecipeBridge};

    fn register_checked_bridge(bridge: RecipeBridge) -> Result<BridgeRegistry, BridgeError> {
        let evidence = bridge.check_laws()?;
        assert_eq!(evidence.get_put_cases, evidence.source_states);
        let mut registry = BridgeRegistry::new();
        registry.insert(Arc::new(bridge))?;
        Ok(registry)
    }
    // ANCHOR_END: recipe_bridge

    #[test]
    fn book_snippet_runs() {
        let bridge = neume_recipe::twelve_to_twenty_four_edo();
        let source = bridge.source().name().to_owned();
        let target = bridge.target().name().to_owned();
        let registry = register_checked_bridge(bridge).unwrap();
        assert!(registry.get(&source, &target).is_some());
    }
}

mod load_device_directory {
    // ANCHOR: load_device_directory
    use std::path::Path;

    use neume_devices::{DeviceRegistry, RegistryError};

    fn load_profiles(path: &Path) -> Result<DeviceRegistry, RegistryError> {
        let mut registry = DeviceRegistry::new();
        registry.load_dir(path)?;
        Ok(registry)
    }
    // ANCHOR_END: load_device_directory

    #[test]
    fn book_snippet_runs() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join("generic.toml"),
            super::GENERIC_PROFILE,
        )
        .unwrap();
        let registry = load_profiles(directory.path()).unwrap();
        assert!(registry.get("generic").is_some());
    }
}

mod load_one_device {
    // ANCHOR: load_one_device
    use neume_devices::{DeviceRegistry, ProfileError, profile_from_toml};

    fn load_one_profile(name: &str, toml_text: &str) -> Result<DeviceRegistry, ProfileError> {
        let profile = profile_from_toml(name, toml_text)?;
        let mut registry = DeviceRegistry::new();
        registry.register(profile);
        Ok(registry)
    }
    // ANCHOR_END: load_one_device

    #[test]
    fn book_snippet_runs() {
        let registry = load_one_profile("generic", super::GENERIC_PROFILE).unwrap();
        assert!(registry.get("generic").is_some());
    }
}

mod compose_device_profiles {
    // ANCHOR: compose_device_profiles
    use neume_devices::{DeviceProfile, ProfileError, compose_profiles, profile_from_toml};

    fn compose_profile_documents(
        base_toml: &str,
        override_toml: &str,
    ) -> Result<DeviceProfile, ProfileError> {
        let base = profile_from_toml("base", base_toml)?;
        let override_profile = profile_from_toml("override", override_toml)?;
        compose_profiles(&base, &override_profile, "combined", None)
    }
    // ANCHOR_END: compose_device_profiles

    #[test]
    fn book_snippet_runs() {
        let combined =
            compose_profile_documents(super::MODERN_PROFILE, super::DIGITAKT_PROFILE).unwrap();
        assert_eq!(combined.name, "combined");
        assert_eq!(combined.identity.model_name, "Digitakt II");
    }
}

mod universal_device_inquiry {
    // ANCHOR: universal_device_inquiry
    use neume_devices::{
        UDIInfo, UdiError, parse_universal_device_inquiry, universal_device_inquiry_request,
    };

    fn identify_device(reply: &[u8]) -> Result<UDIInfo, UdiError> {
        let request = universal_device_inquiry_request(0x7f)?;
        send_midi_sysex(&request);
        parse_universal_device_inquiry(reply)
    }

    fn send_midi_sysex(_message: &[u8]) {
        // Send through the MIDI backend selected by the application.
    }
    // ANCHOR_END: universal_device_inquiry

    #[test]
    fn book_snippet_runs() {
        let reply = [
            0xF0, 0x7E, 0x10, 0x06, 0x02, 0x41, 0x42, 0x00, 0x05, 0x00, 0x01, 0x02, 0x03, 0x04,
            0xF7,
        ];
        let info = identify_device(&reply).unwrap();
        assert_eq!(info.device_id, 0x10);
    }
}

mod handler_composition {
    // ANCHOR: handler_composition
    use neume_dsl::{
        Program,
        handlers::{DslSchedHandler, DslSchemaHandler},
    };
    use neume_effect::Chain;

    fn handlers_for(program: &Program) -> Chain<DslSchedHandler<'_>, DslSchemaHandler<'_>> {
        Chain::new(
            DslSchedHandler::new(program),
            DslSchemaHandler::new(program),
        )
    }
    // ANCHOR_END: handler_composition

    #[test]
    fn book_snippet_runs() {
        let program = neume_dsl::parse(super::PROGRAM_SOURCE).unwrap();
        let _handlers = handlers_for(&program);
    }
}

mod compose_genres {
    // ANCHOR: compose_genres
    use neume_genres::{ComposeError, Genre, compose_genres, genre, merge_genres};

    fn compose_registered(names: &[&str]) -> Result<Genre, ComposeError> {
        compose_genres(names, None, None)
    }

    fn merge_with_policy(left: &str, right: &str, policy: &str) -> Result<Genre, ComposeError> {
        let left = genre(left).ok_or_else(|| ComposeError::Unknown(left.to_owned()))?;
        let right = genre(right).ok_or_else(|| ComposeError::Unknown(right.to_owned()))?;
        merge_genres(
            left,
            right,
            &format!(
                "{left_name} + {right_name}",
                left_name = left.name,
                right_name = right.name
            ),
            Some(policy),
        )
    }
    // ANCHOR_END: compose_genres

    #[test]
    fn book_snippet_runs() {
        let composed = compose_registered(&["techno", "dub"]).unwrap();
        assert!(composed.name.contains("techno"));
        let merged = merge_with_policy("techno", "dub", "take_left").unwrap();
        assert_eq!(merged.name, "techno + dub");
    }
}

mod external_package {
    // ANCHOR: external_package
    use neume_package::{
        ComponentContract, ComponentError, ComponentImplementation, ComponentKind,
        ComponentRequest, Documentation, ModelingLimit, ObjectSort, PackageContract,
        PackageDefinition, PackageId, PackageValue, PackageVersion, Provenance, SourceReference,
        StableKey, Vocabulary,
    };

    const SORT: &str = "org.example.echo.call";

    fn key(value: &str) -> StableKey {
        StableKey::new(value).expect("package keys are stable identifiers")
    }

    struct EchoComponent(StableKey);

    impl ComponentImplementation for EchoComponent {
        fn key(&self) -> StableKey {
            self.0.clone()
        }

        fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
            Ok(request.input.clone())
        }
    }

    fn external_package() -> PackageDefinition {
        let component = |name: &str, kind: ComponentKind| {
            ComponentContract::new(
                key(name),
                kind,
                format!("Public echo-package {kind:?} component"),
                "Values in the tutorial echo package.",
                "Supply the tutorial's declared echo value.",
            )
            .with_input_sort(key(SORT))
            .with_output_sort(key(SORT))
        };
        let constructor = component("org.example.echo.construct", ComponentKind::Constructor);
        let notation = component("org.example.echo.notation", ComponentKind::Notation);
        let transform = component("org.example.echo.reverse", ComponentKind::TypedTransform);
        let realizer = component("org.example.echo.realize", ComponentKind::Realizer);
        let diagnostic = component("org.example.echo.diagnose", ComponentKind::Diagnostic);

        let mut contract = PackageContract::new(
            PackageId::new("org.example.echo").expect("reverse-domain package id"),
            PackageVersion::new(1, 0, 0),
            "A synthetic downstream package used to demonstrate the public boundary.",
        );
        contract.vocabulary = Vocabulary {
            object_sorts: vec![ObjectSort {
                key: key(SORT),
                description: "An ordered call-and-response phrase.".to_owned(),
            }],
        };
        contract.constructors.push(constructor.clone());
        contract.notation.push(notation.clone());
        contract.typed_transforms.push(transform.clone());
        contract.realizers.push(realizer.clone());
        contract.diagnostics.push(diagnostic.clone());
        contract.provenance = Provenance {
            authors: vec!["Package Author".to_owned()],
            attribution: vec!["Synthetic API example".to_owned()],
            sources: vec![SourceReference {
                key: key("org.example.echo.source"),
                citation: "Synthetic fixture; no cultural model is claimed.".to_owned(),
                locator: None,
            }],
        };
        contract.documentation = Documentation {
            overview: "Explain what the model represents.".to_owned(),
            tutorials: vec!["docs/tutorial.md".to_owned()],
            reference: vec!["docs/reference.md".to_owned()],
        };
        contract.modeling_limits.push(ModelingLimit {
            key: key("org.example.echo.limit.synthetic"),
            description: "This example proves API openness, not authenticity.".to_owned(),
        });

        PackageDefinition::new(contract)
            .with_component(EchoComponent(constructor.key))
            .with_component(EchoComponent(notation.key))
            .with_component(EchoComponent(transform.key))
            .with_component(EchoComponent(realizer.key))
            .with_component(EchoComponent(diagnostic.key))
    }
    // ANCHOR_END: external_package

    #[test]
    fn book_snippet_runs() {
        let mut registry = neume_package::PackageRegistry::new(
            neume_package::RegistryId::new("book.external.registry").unwrap(),
        );
        let snapshot = registry.register(external_package()).unwrap();
        let output = snapshot
            .invoke(
                &key("org.example.echo.construct"),
                &ComponentRequest::new(PackageValue::Text("call answer".to_owned())),
            )
            .unwrap();
        assert_eq!(output, PackageValue::Text("call answer".to_owned()));
    }
}

mod serial_workshop {
    use std::path::Path;

    use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
    use neume_output::write_midi;
    use neume_pattern_transform::{
        PatternTransform, PatternTransformArg, PatternTransformContext, SeriesTransform,
    };
    use neume_serial::{
        OrderedSeries, PitchClassSet, SerialError, SerialOperation, SetClassRelation,
        SetClassRelations,
    };
    use neume_stoch::SeedPath;

    // ANCHOR: serial_order_and_set
    fn source_material() -> Result<(OrderedSeries, PitchClassSet), SerialError> {
        let row = OrderedSeries::try_new([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10])?;
        assert!(row.is_twelve_tone_row());

        // Forgetting order is explicit. Sets collapse duplicate membership;
        // ordered series retain position and repetition.
        let sonority = PitchClassSet::try_new([0, 1, 4, 6, 0])?;
        assert_eq!(sonority.pitch_classes(), vec![0, 1, 4, 6]);
        assert_eq!(sonority.prime_form(), vec![0, 1, 4, 6]);
        assert_eq!(
            sonority.interval_class_vector().counts(),
            [1, 1, 1, 1, 1, 1]
        );

        Ok((row, sonority))
    }
    // ANCHOR_END: serial_order_and_set

    // ANCHOR: serial_row_forms
    fn derive_row_forms(row: &OrderedSeries) -> Result<Vec<OrderedSeries>, SerialError> {
        let inversion = SerialOperation::inversion(3);
        let multiplication = SerialOperation::multiplication(5)?;
        let composite = SerialOperation::new(7, true, true, 5)?;

        // The checked affine/order action has an actual group inverse.
        let transformed = row.apply(composite);
        assert_eq!(transformed.apply(composite.inverse()), *row);

        Ok(vec![
            row.clone(),
            row.apply(inversion),
            row.apply(multiplication),
            row.retrograde(),
        ])
    }
    // ANCHOR_END: serial_row_forms

    // ANCHOR: serial_relations
    fn inspect_partitions(row: &OrderedSeries) -> Result<(), SerialError> {
        let z15 = PitchClassSet::try_new([0, 1, 4, 6])?;
        let z29 = PitchClassSet::try_new([0, 1, 3, 7])?;
        let relation = SetClassRelations::between(z15, z29);
        assert_eq!(relation.relations(), &[SetClassRelation::ZRelated]);

        // Search is exhaustive over the finite, checked operation carrier.
        // Every reported partner is verified to complete the aggregate.
        let partners = row.combinatorial_partners(6)?;
        assert!(!partners.is_empty());
        for partner in partners {
            let halves = partner
                .relation()
                .left_segment()
                .union(partner.relation().right_segment());
            assert_eq!(halves.len(), 12);
            assert_eq!(row.apply(partner.operation()), *partner.series());
        }
        Ok(())
    }
    // ANCHOR_END: serial_relations

    fn transform_context(span: i64) -> PatternTransformContext {
        PatternTransformContext {
            span,
            cycle: CycleForm::new(480, vec![4], 0, vec![StrokeClass::Anchor])
                .expect("tutorial cycle is valid"),
            ppq: 480,
            channel: 0,
            voice_name: "serial-study".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
        }
    }

    fn shaped_prime(row: &OrderedSeries) -> Pattern<MidiEvent> {
        let onsets = [
            0, 240, 480, 840, 960, 1320, 1560, 1920, 2160, 2640, 2880, 3360,
        ];
        let durations = [180, 180, 300, 90, 300, 180, 300, 420, 180, 180, 300, 420];
        let registers = [60, 61, 64, 74, 67, 66, 69, 80, 75, 65, 71, 82];
        let velocities = [82, 72, 90, 66, 86, 70, 92, 68, 84, 70, 88, 76];
        let events = row
            .pitch_classes()
            .into_iter()
            .enumerate()
            .map(|(index, pitch_class)| {
                let reference = registers[index];
                let pitch = reference - (reference % 12) + pitch_class;
                MidiEvent::new(onsets[index], durations[index], pitch, velocities[index], 0)
                    .expect("tutorial MIDI fields are valid")
            });
        Pattern::from_events(events, "serial-study")
    }

    fn transform_pattern(
        source: &Pattern<MidiEvent>,
        operation: &str,
        parameter: i32,
    ) -> Pattern<MidiEvent> {
        SeriesTransform
            .apply(
                source,
                &[
                    PatternTransformArg::Symbol(operation.to_owned()),
                    PatternTransformArg::Int(parameter),
                ],
                &transform_context(3840),
            )
            .expect("the structural operation is applicable to the MIDI realization")
            .0
    }

    fn pitch_classes(pattern: &Pattern<MidiEvent>) -> Vec<u8> {
        pattern
            .events()
            .iter()
            .map(|event| event.pitch() % 12)
            .collect()
    }

    // ANCHOR: serial_listening_study
    fn write_listening_study(
        row: &OrderedSeries,
        output: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Compose rhythm, articulation, and register once around P0.
        let prime = shaped_prime(row);

        // The existing pattern-transform layer realizes the same operations
        // while preserving onset, duration, velocity, and registral proximity.
        let inversion = transform_pattern(&prime, "i", 3)
            .transpose(-12)
            .with_channel(1)
            .shift(960);
        let multiplication = transform_pattern(&prime, "m", 5).shift(4320);
        let return_ = transform_pattern(&prime, "r", 0)
            .with_channel(1)
            .shift(8160);

        assert_eq!(pitch_classes(&inversion), row.invert(3).pitch_classes());
        assert_eq!(
            pitch_classes(&multiplication),
            row.multiply(5)?.pitch_classes()
        );
        assert_eq!(pitch_classes(&return_), row.retrograde().pitch_classes());

        let study = prime
            .merge(&inversion)
            .merge(&multiplication)
            .merge(&return_);
        write_midi(&study, output, 96.0, 480, "serial-study", &[], Some(12_000))?;
        Ok(())
    }
    // ANCHOR_END: serial_listening_study

    #[test]
    fn book_snippets_run() {
        let (row, _) = source_material().unwrap();
        let forms = derive_row_forms(&row).unwrap();
        assert_eq!(forms.len(), 4);
        inspect_partitions(&row).unwrap();

        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("serial-study.mid");
        write_listening_study(&row, &output).unwrap();
        assert!(output.metadata().unwrap().len() > 0);
    }

    #[test]
    #[ignore = "writes the tutorial MIDI artifact on explicit request"]
    fn write_serial_study_midi() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let directory = workspace.join("target/book");
        std::fs::create_dir_all(&directory).unwrap();
        let output = directory.join("serial-study.mid");
        let (row, _) = source_material().unwrap();
        write_listening_study(&row, &output).unwrap();
        println!("wrote {}", output.display());
    }
}

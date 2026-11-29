//! Same-source semantic smoke for native and freestanding WebAssembly builds.

use std::sync::Arc;

use neume_app::{ApplicationCompositionRoot, document::DocumentSession};
use neume_dsl::{
    diagnostic::Diagnostic,
    parse,
    resolver::{ProjectModuleSource, ResolverError},
    voice_spans::voice_spans,
};
use neume_package::RegistryId;
use neume_pattern_transform::default_registry;

const LARGE_SCORE: &str = include_str!("../../../examples/compositions/microhouse_d_dorian.neu");
const NIGHT_AXIS: &str =
    include_str!("../../../examples/compositions/night_axis/night_axis_master.neu");
const PHRASE: &str = concat!(
    "import '../motifs/phrase'\n",
    "voice phrase with synth :pluck = theme |> transpose(2)\n",
);

fn main() {
    let program = parse(LARGE_SCORE).expect("the maintained large score parses");
    let spans = voice_spans(LARGE_SCORE);
    assert!(LARGE_SCORE.len() > 16 * 1024);
    assert_eq!(
        spans.len(),
        program
            .statements
            .iter()
            .filter(|statement| matches!(statement, neume_dsl::Stmt::VoiceDecl { .. }))
            .count()
    );
    assert!(spans.iter().any(|(name, _)| name == "kick"));
    assert!(!parse(NIGHT_AXIS).unwrap().statements.is_empty());
    assert!(!voice_spans(NIGHT_AXIS).is_empty());

    let app = ApplicationCompositionRoot::assemble(
        RegistryId::new("test.application.portable").unwrap(),
        [],
        Arc::new(default_registry()),
    )
    .expect("application assembles without host resources");
    let mut document = DocumentSession::default();
    let initial = document.load(PHRASE, None).unwrap();
    assert_eq!(document.request_compile(), initial);
    let modules = ProjectModuleSource::new(
        [
            ("motifs/phrase.neu", "import './cells'\nexport theme\n"),
            (
                "motifs/cells.neu",
                "let theme = \"c4@2 [e4@2 g4] c5\"\nlet private = \"60\"\n",
            ),
        ],
        &[],
    )
    .expect("project module snapshot");
    let voice = parse(document.source()).expect("edited source parses");
    let voice = modules
        .resolve(&voice, "scores")
        .expect("resolve the snapshotted imports");
    assert!(!voice.statements.iter().any(
        |statement| matches!(statement, neume_dsl::Stmt::LetDecl { name, .. } if name == "private")
    ));
    let outside = parse("import '../../outside'\n").unwrap();
    assert!(matches!(
        modules.resolve(&outside, "scores"),
        Err(ResolverError::ProjectPath { .. })
    ));
    let traced = app
        .schedule_traced(&voice)
        .expect("application schedules and traces");
    let events: Vec<_> = traced.schedule.voices["phrase"]
        .events()
        .iter()
        .map(|event| (event.start_tick(), event.duration_ticks(), event.pitch()))
        .collect();
    assert_eq!(
        events,
        [
            (0, 960, 62),
            (960, 320, 66),
            (1280, 160, 69),
            (1440, 480, 74)
        ]
    );
    let [application] = traced.trace.transform_applications.as_slice() else {
        panic!("trace should contain one transform application");
    };
    assert_eq!(application.voice, "phrase");
    assert_eq!(application.transform, "transpose");
    assert_eq!(application.args, ["2"]);
    let accepted = document.finish_compile(initial, true).unwrap();
    assert!(document.mark_sounding(accepted));

    let malformed = "voice phrase with synth :pluck =\n";
    let invalid = document.replace(initial, malformed).unwrap();
    assert_eq!(document.request_compile(), invalid);
    let error = parse(document.source()).expect_err("missing voice body diagnoses");
    let diagnostic = Diagnostic::from_walk_error(&error, document.source(), "fixture.neu");
    assert_eq!(diagnostic.code.0, "E_PARSE");
    assert!(document.finish_compile(invalid, false).is_none());
    assert_eq!(document.sounding_revision(), Some(initial));

    #[cfg(all(target_family = "wasm", target_os = "unknown"))]
    {
        let admitted = format!(
            "voice phrase on default = {}\"64\"\n",
            "\"60\" >> ".repeat(15)
        );
        assert!(parse(&admitted).is_ok());
        let nested = format!(
            "voice phrase on default = {}\"64\"\n",
            "\"60\" >> ".repeat(256)
        );
        let error = parse(&nested).expect_err("deep syntax is rejected before walking");
        assert!(matches!(
            error,
            neume_dsl::walk::WalkError::SyntaxDepthLimit { .. }
        ));
        assert_eq!(
            Diagnostic::from_walk_error(&error, &nested, "deep.neu")
                .code
                .0,
            "E_PARSE_LIMIT"
        );
        assert!(voice_spans(&nested).is_empty());
    }
}

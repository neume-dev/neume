//! Print one grammar-driven ABC emission for manual inspection.

fn main() {
    use neume_foreign::views::{ProgramView, VoiceView, abc_view::emit};
    let p = ProgramView {
        bpm: Some(124),
        voices: vec![
            VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                body: "\"bd ~ bd ~\"".into(),
            },
            VoiceView {
                name: "snare".into(),
                bus: "drums".into(),
                body: "\"~ sn ~ sn\"".into(),
            },
        ],
        complement: vec![],
    };
    let emitted = emit(&p).expect("abc emit");
    println!("--EMITTED--\n{emitted}\n----");
}

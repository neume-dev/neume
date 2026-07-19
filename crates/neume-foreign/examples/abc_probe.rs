fn main() {
    use neume_foreign::views::{abc_view::emit, ProgramView, VoiceView};
    let p = ProgramView {
        bpm: Some(124),
        voices: vec![
            VoiceView { name: "kick".into(), bus: "drums".into(), body: "\"bd ~ bd ~\"".into() },
            VoiceView { name: "snare".into(), bus: "drums".into(), body: "\"~ sn ~ sn\"".into() },
        ],
        complement: vec![],
    };
    println!("--EMITTED--\n{}\n----", emit(&p));
}

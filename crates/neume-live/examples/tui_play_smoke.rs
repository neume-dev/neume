//! Reproduce the TUI's exact start sequence to debug "no sound" reports.

use std::time::Duration;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let path = arguments
        .next()
        .expect("usage: tui_play_smoke <program> <audio-profile>");
    let audio_profile_path = arguments
        .next()
        .expect("usage: tui_play_smoke <program> <audio-profile>");
    let audio_profile_source =
        std::fs::read_to_string(&audio_profile_path).expect("read audio profile");
    let audio_profile =
        neume_rt::AudioProfile::from_toml(&audio_profile_source).expect("parse audio profile");
    let src = std::fs::read_to_string(&path).expect("read");
    let prog = neume_dsl::parse(&src).expect("parse");
    let mut session = neume_live::from_program(&prog, "smoke").expect("from_program");
    let plugins = neume_live::live_plugins::from_program(&prog, &mut session);

    eprintln!("--- diagnostics ---");
    for d in &plugins.diagnostics {
        eprintln!("plugin: {}", d.summary());
    }
    eprintln!("--- plugin instruments ---");
    let mut any_plugin = false;
    for (i, slot) in plugins.instruments.iter().enumerate() {
        if let Some(host) = slot.as_ref() {
            eprintln!(
                "  track {i}: {} ({})",
                host.plugin_name(),
                host.plugin_vendor()
            );
            any_plugin = true;
        }
    }
    if !any_plugin {
        eprintln!("  (none)");
    }
    eprintln!(
        "--- session: {} tracks, arrangement {} sections ---",
        session.tracks.len(),
        session.arrangement.len()
    );
    for (i, t) in session.tracks.iter().enumerate() {
        eprintln!(
            "  track {i}: name={} output={} mute={}",
            t.name, t.output, t.mute
        );
    }

    let options = neume_live::RuntimeOptions {
        auto_start_arrangement: !session.arrangement.is_empty(),
        loop_arrangement: false,
        audio_profile: Some(audio_profile),
        ..neume_live::RuntimeOptions::default()
    };
    eprintln!("--- starting runtime (mirrors TUI options) ---");
    let rt = match neume_live::LiveRuntime::start_with_plugins(session, plugins, &options) {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("start_with_plugins error: {e}");
            return;
        }
    };
    eprintln!("audio: {} Hz, {} ch", rt.sample_rate(), rt.channels());
    rt.set_launch_quantize(neume_live::LaunchQuantize::None);
    rt.play();
    eprintln!("--- pumping 3 seconds ---");
    for tick in 0..30 {
        std::thread::sleep(Duration::from_millis(100));
        let snap = rt.snapshot();
        if tick % 5 == 0 {
            eprintln!(
                "  t=0.{tick}s playing={} peak=({:.4}, {:.4}) voices={} blocks={}",
                snap.playing, snap.peak_l, snap.peak_r, snap.voice_count, snap.block_count
            );
        }
    }
    eprintln!("--- done ---");
}

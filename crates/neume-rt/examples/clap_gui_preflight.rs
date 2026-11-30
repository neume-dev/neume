//! Opt-in installed CLAP editor test. Run this as a standalone example so
//! Cocoa editor methods execute on the process main thread. The editor
//! is created, measured, and destroyed without attaching or showing it.
//!
//! Set `NEUME_TEST_CLAP_PATH` and `NEUME_TEST_CLAP_PLUGIN_ID`, then run
//! `cargo run --locked -p neume-rt --example clap_gui_preflight`.

use neume_rt::{ClapHost, PluginHost};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var_os("NEUME_TEST_CLAP_PATH").ok_or("set NEUME_TEST_CLAP_PATH")?;
    let id = std::env::var("NEUME_TEST_CLAP_PLUGIN_ID")?;
    let mut host = ClapHost::open(path, id)?;
    host.activate(48_000.0, 64)?;
    assert!(host.has_gui(), "the selected plugin must advertise a GUI");
    assert_eq!(host.gui_size(), None, "no size before create");

    #[cfg(target_os = "macos")]
    let mut host = std::thread::spawn(move || {
        assert!(host.prepare_gui().is_err(), "Cocoa preflight needs main");
        host
    })
    .join()
    .expect("worker thread joins");

    for _ in 0..2 {
        let size = host.prepare_gui()?;
        assert!(size.is_some_and(|(width, height)| width > 0 && height > 0));
        assert_eq!(host.prepare_gui()?, size, "preflight is idempotent");
        assert_eq!(host.gui_size(), size, "host caches the preferred size");
        assert!(!host.gui_is_open(), "preflight keeps the editor hidden");
        host.close_gui()?;
        host.close_gui()?;
        assert_eq!(host.gui_size(), None, "close resets the preferred size");
        println!("Created and destroyed hidden CLAP editor at {size:?}");
    }
    host.deactivate();
    Ok(())
}

//! Host the standalone Max patch on loopback and one inherited application pipe.

use std::io;
use std::sync::Arc;

use neume_bus::{EndpointNamespace, EndpointPath, EndpointValue};
use neume_control::{
    ApplicationPortConfig, ApplicationRuntimeBoundary, JsonRpcApplicationDispatcher,
    LiveApplicationPort, LocalAuthPolicy, LocalClientOrigin, LocalRequestContext,
    RuntimeLoadStatus, serve_stdio,
};
use neume_live::{
    EndpointPublication, LivePlugins, LiveRuntime, OscControlInput, OscControlInputConfig,
    OscQueryServer, OscQueryServerConfig, RuntimeOptions, RuntimeSnapshot, Session,
    SessionLoadReceipt,
};
use neume_rt::{AudioProfile, OscInputConfig, enumerate_audio_devices};

struct SharedRuntime(Arc<LiveRuntime>);

impl ApplicationRuntimeBoundary for SharedRuntime {
    type LoadReceipt = SessionLoadReceipt;

    fn snapshot(&self) -> RuntimeSnapshot {
        self.0.snapshot()
    }

    fn try_play(&self) -> bool {
        self.0.try_play()
    }

    fn try_stop(&self) -> bool {
        self.0.try_stop()
    }

    fn write_endpoint(
        &self,
        namespace: &EndpointNamespace,
        path: &EndpointPath,
        value: &EndpointValue,
    ) -> Result<(), String> {
        ApplicationRuntimeBoundary::write_endpoint(&*self.0, namespace, path, value)
    }

    fn admit_session_load(
        &self,
        session: Session,
        plugins: LivePlugins,
    ) -> Result<Self::LoadReceipt, String> {
        self.0.admit_session_load(session, plugins)
    }

    fn load_status(&self, receipt: &Self::LoadReceipt) -> RuntimeLoadStatus {
        self.0.load_status(receipt)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let Some(profile) = args.next().filter(|_| args.next().is_none()) else {
        return Err(io::Error::other("usage: max_loopback PROFILE.toml").into());
    };
    let bearer = std::env::var("NEUME_MAX_LOCAL_BEARER")?;
    let auth = LocalAuthPolicy::new(bearer.clone())?;
    let audio_profile = AudioProfile::from_toml(&std::fs::read_to_string(profile)?)?;
    let runtime = Arc::new(LiveRuntime::start(
        Session::new("Max loopback"),
        &RuntimeOptions {
            audio_profile: Some(audio_profile),
            ..RuntimeOptions::default()
        },
    )?);
    let publication = Arc::new(EndpointPublication::new(EndpointNamespace::default()));
    let application = LiveApplicationPort::new(
        Arc::new(neume_standard::standard()?.clone()),
        SharedRuntime(Arc::clone(&runtime)),
        enumerate_audio_devices(),
        Arc::clone(&publication),
        ApplicationPortConfig::default(),
    )?;

    let osc = OscControlInput::bind(
        Arc::clone(&runtime),
        Arc::clone(&publication),
        OscControlInputConfig {
            network: OscInputConfig {
                bind: "127.0.0.1:9012".parse()?,
                ..OscInputConfig::default()
            },
            ..OscControlInputConfig::default()
        },
    )?;
    let _discovery = OscQueryServer::bind(
        &publication,
        OscQueryServerConfig {
            bind: "127.0.0.1:5680".parse()?,
            osc_address: osc.local_addr(),
            host_name: "Neume for Max".to_owned(),
            ..OscQueryServerConfig::default()
        },
    )?;

    let result = serve_stdio(
        &JsonRpcApplicationDispatcher::new(&application, auth),
        io::stdin().lock(),
        io::stdout().lock(),
        LocalRequestContext {
            origin: LocalClientOrigin::LocalProcess,
            bearer: Some(&bearer),
        },
    );
    runtime.stop();
    result?;
    Ok(())
}

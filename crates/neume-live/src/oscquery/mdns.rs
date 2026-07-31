//! Safe DNS-SD publication for the OSCQuery HTTP service.

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use mdns_sd::{DaemonEvent, ServiceDaemon, ServiceInfo};
use thiserror::Error;

use super::OscQueryAuthorization;

const OSCQUERY_SERVICE_TYPE: &str = "_oscjson._tcp.local.";
const ANNOUNCEMENT_TIMEOUT: Duration = Duration::from_secs(3);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// Optional standards-based discovery of the OSCQuery HTTP endpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OscQueryMdnsConfig {
    /// Do not advertise the service. This is the safe loopback default.
    #[default]
    Disabled,
    /// Advertise one concrete HTTP address as `_oscjson._tcp`.
    Advertise {
        /// Human-readable DNS-SD service instance name.
        service_name: String,
        /// DNS hostname ending in `.local.`.
        service_hostname: String,
        /// Concrete local interface address placed in the service record.
        advertised_ip: IpAddr,
    },
}

/// Failure to configure or announce OSCQuery through DNS-SD.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum OscQueryMdnsError {
    /// The DNS-SD configuration disagrees with the HTTP bind or authorization.
    #[error("invalid OSCQuery DNS-SD configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// The standard service record could not be constructed.
    #[error("invalid OSCQuery DNS-SD service record: {0}")]
    InvalidService(String),
    /// The safe mDNS daemon could not start or accept a command.
    #[error("OSCQuery DNS-SD daemon: {0}")]
    Daemon(String),
    /// The host cannot provide the requested multicast capability.
    #[error("OSCQuery DNS-SD is unavailable on this host: {0}")]
    Capability(String),
    /// No successful announcement was observed within the fixed deadline.
    #[error("OSCQuery DNS-SD announcement timed out")]
    AnnouncementTimeout,
}

pub(super) struct OscQueryMdnsAdvertisement {
    daemon: Option<ServiceDaemon>,
    fullname: String,
}

impl OscQueryMdnsAdvertisement {
    pub(super) fn open(
        config: &OscQueryMdnsConfig,
        authorization: &OscQueryAuthorization,
        http_address: SocketAddr,
    ) -> Result<Option<Self>, OscQueryMdnsError> {
        let OscQueryMdnsConfig::Advertise {
            service_name,
            service_hostname,
            advertised_ip,
        } = config
        else {
            return Ok(None);
        };
        validate_advertisement(
            service_name,
            service_hostname,
            *advertised_ip,
            authorization,
            http_address,
        )?;

        let service = ServiceInfo::new(
            OSCQUERY_SERVICE_TYPE,
            service_name,
            service_hostname,
            *advertised_ip,
            http_address.port(),
            None,
        )
        .map_err(|error| OscQueryMdnsError::InvalidService(error.to_string()))?;
        let fullname = service.get_fullname().to_owned();
        let daemon =
            ServiceDaemon::new().map_err(|error| OscQueryMdnsError::Daemon(error.to_string()))?;
        let monitor = match daemon.monitor() {
            Ok(monitor) => monitor,
            Err(error) => {
                shutdown_daemon(&daemon, None);
                return Err(OscQueryMdnsError::Daemon(error.to_string()));
            }
        };
        if let Err(error) = daemon.register(service) {
            shutdown_daemon(&daemon, None);
            return Err(OscQueryMdnsError::Daemon(error.to_string()));
        }

        let deadline = Instant::now() + ANNOUNCEMENT_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                shutdown_daemon(&daemon, Some(&fullname));
                return Err(OscQueryMdnsError::AnnouncementTimeout);
            }
            match monitor.recv_timeout(remaining) {
                Ok(DaemonEvent::Announce(announced, _))
                    if announced.eq_ignore_ascii_case(&fullname) =>
                {
                    return Ok(Some(Self {
                        daemon: Some(daemon),
                        fullname,
                    }));
                }
                Ok(DaemonEvent::Error(error)) => {
                    shutdown_daemon(&daemon, Some(&fullname));
                    return Err(OscQueryMdnsError::Capability(error.to_string()));
                }
                Ok(_) => {}
                Err(_) => {
                    shutdown_daemon(&daemon, Some(&fullname));
                    return Err(OscQueryMdnsError::AnnouncementTimeout);
                }
            }
        }
    }

    #[cfg(test)]
    fn fullname(&self) -> &str {
        &self.fullname
    }
}

impl Drop for OscQueryMdnsAdvertisement {
    fn drop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            shutdown_daemon(&daemon, Some(&self.fullname));
        }
    }
}

fn validate_advertisement(
    service_name: &str,
    service_hostname: &str,
    advertised_ip: IpAddr,
    authorization: &OscQueryAuthorization,
    http_address: SocketAddr,
) -> Result<(), OscQueryMdnsError> {
    if service_name.trim().is_empty() || service_name.chars().any(char::is_control) {
        return Err(OscQueryMdnsError::InvalidConfiguration(
            "the service name must be nonempty and contain no control characters",
        ));
    }
    if service_hostname.trim().is_empty() || service_hostname.chars().any(char::is_control) {
        return Err(OscQueryMdnsError::InvalidConfiguration(
            "the service hostname must be nonempty and contain no control characters",
        ));
    }
    if advertised_ip.is_unspecified() || advertised_ip.is_multicast() {
        return Err(OscQueryMdnsError::InvalidConfiguration(
            "the advertised IP must be a concrete unicast interface address",
        ));
    }
    if !http_address.ip().is_unspecified() && http_address.ip() != advertised_ip {
        return Err(OscQueryMdnsError::InvalidConfiguration(
            "the advertised IP must match the concrete HTTP bind address",
        ));
    }
    if !authorization.permits_bind(advertised_ip) {
        return Err(OscQueryMdnsError::InvalidConfiguration(
            "a non-loopback advertisement requires explicit HTTP authorization",
        ));
    }
    Ok(())
}

fn shutdown_daemon(daemon: &ServiceDaemon, fullname: Option<&str>) {
    if let Some(fullname) = fullname
        && let Ok(receiver) = daemon.unregister(fullname)
    {
        let _ = receiver.recv_timeout(SHUTDOWN_TIMEOUT);
    }
    if let Ok(receiver) = daemon.shutdown() {
        let _ = receiver.recv_timeout(SHUTDOWN_TIMEOUT);
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, UdpSocket};
    use std::sync::atomic::{AtomicU64, Ordering};

    use mdns_sd::{DaemonStatus, ServiceEvent};

    use super::*;

    static INSTANCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn disabled_is_a_zero_capability_default() {
        assert!(
            OscQueryMdnsAdvertisement::open(
                &OscQueryMdnsConfig::Disabled,
                &OscQueryAuthorization::LoopbackOnly,
                SocketAddr::from((Ipv4Addr::LOCALHOST, 8000)),
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn advertisement_must_match_the_http_security_boundary() {
        let result = validate_advertisement(
            "Neume",
            "neume.local.",
            "192.0.2.10".parse().unwrap(),
            &OscQueryAuthorization::LoopbackOnly,
            "0.0.0.0:8000".parse().unwrap(),
        );
        assert!(matches!(
            result,
            Err(OscQueryMdnsError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn stock_dns_sd_client_resolves_then_observes_removal() {
        let Some(local_ip) = usable_non_loopback_ip() else {
            eprintln!("skipping DNS-SD fixture because no non-loopback route is available");
            return;
        };
        let serial = INSTANCE.fetch_add(1, Ordering::Relaxed);
        let service_name = format!("neume-oscquery-{}-{serial}", std::process::id());
        let service_hostname = format!("neume-oscquery-{}-{serial}.local.", std::process::id());
        let browser = match ServiceDaemon::new() {
            Ok(browser) => browser,
            Err(error) => {
                eprintln!("skipping DNS-SD fixture because the browser cannot start: {error}");
                return;
            }
        };
        let events = match browser.browse(OSCQUERY_SERVICE_TYPE) {
            Ok(events) => events,
            Err(error) => {
                eprintln!("skipping DNS-SD fixture because browse is unavailable: {error}");
                shutdown_browser(&browser);
                return;
            }
        };
        let authorization =
            OscQueryAuthorization::explicit_ip_allow_list([local_ip], "fixture-token").unwrap();
        let advertisement = match OscQueryMdnsAdvertisement::open(
            &OscQueryMdnsConfig::Advertise {
                service_name,
                service_hostname,
                advertised_ip: local_ip,
            },
            &authorization,
            SocketAddr::new(local_ip, 47_321),
        ) {
            Ok(Some(advertisement)) => advertisement,
            Err(
                error @ (OscQueryMdnsError::Capability(_) | OscQueryMdnsError::AnnouncementTimeout),
            ) => {
                eprintln!("skipping DNS-SD fixture because multicast is unavailable: {error}");
                shutdown_browser(&browser);
                return;
            }
            Ok(None) => panic!("enabled DNS-SD advertisement returned no handle"),
            Err(error) => panic!("DNS-SD advertisement failed: {error}"),
        };
        let fullname = advertisement.fullname().to_owned();
        wait_for_service_event(&events, &fullname, true);
        drop(advertisement);
        wait_for_service_event(&events, &fullname, false);
        shutdown_browser(&browser);
    }

    fn usable_non_loopback_ip() -> Option<IpAddr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect("192.0.2.1:9").ok()?;
        let address = socket.local_addr().ok()?.ip();
        (!address.is_unspecified() && !address.is_loopback()).then_some(address)
    }

    fn wait_for_service_event(
        events: &mdns_sd::Receiver<ServiceEvent>,
        fullname: &str,
        resolved: bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Ok(event) =
            events.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            match event {
                ServiceEvent::ServiceResolved(info)
                    if resolved && info.get_fullname().eq_ignore_ascii_case(fullname) =>
                {
                    return;
                }
                ServiceEvent::ServiceRemoved(_, removed)
                    if !resolved && removed.eq_ignore_ascii_case(fullname) =>
                {
                    return;
                }
                _ => {}
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        panic!(
            "stock DNS-SD client did not observe {} for {fullname}",
            if resolved { "resolution" } else { "removal" }
        );
    }

    fn shutdown_browser(browser: &ServiceDaemon) {
        let receiver = browser.shutdown().expect("browser shutdown accepted");
        assert_eq!(
            receiver
                .recv_timeout(SHUTDOWN_TIMEOUT)
                .expect("browser shutdown completes"),
            DaemonStatus::Shutdown
        );
    }
}

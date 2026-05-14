//! Real-time OSC output via `rosc` + UDP.
//!
//! [`OscSink`] holds a UDP socket bound to an ephemeral local port
//! and a remote address. Each [`send`] call serialises the message
//! into an OSC packet and writes it to the socket.

use std::net::{SocketAddr, UdpSocket};

use rosc::OscMessage;

/// OSC sink: one outbound UDP socket pointed at one remote.
pub struct OscSink {
    socket: UdpSocket,
    target: SocketAddr,
}

/// Failure modes for [`OscSink`].
#[derive(Debug, thiserror::Error)]
pub enum OscError {
    /// Could not bind / connect the UDP socket.
    #[error("OSC socket: {0}")]
    Io(#[from] std::io::Error),
    /// rosc rejected the message during encoding.
    #[error("OSC encode: {0}")]
    Encode(String),
}

impl OscSink {
    /// Bind a UDP socket on `local` and target `remote`. Use
    /// `0.0.0.0:0` for `local` to pick an ephemeral port.
    pub fn open(local: &str, remote: &str) -> Result<Self, OscError> {
        let socket = UdpSocket::bind(local)?;
        let target: SocketAddr = remote.parse().map_err(|e: std::net::AddrParseError| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string())
        })?;
        Ok(Self { socket, target })
    }

    /// Send an OSC message.
    pub fn send(&self, message: OscMessage) -> Result<(), OscError> {
        let packet = rosc::OscPacket::Message(message);
        let buf = rosc::encoder::encode(&packet).map_err(|e| OscError::Encode(format!("{e}")))?;
        self.socket.send_to(&buf, self.target)?;
        Ok(())
    }

    /// Convenience: emit `/address f` with a single `f32` argument.
    pub fn send_float(&self, address: &str, value: f32) -> Result<(), OscError> {
        self.send(OscMessage {
            addr: address.to_owned(),
            args: vec![rosc::OscType::Float(value)],
        })
    }

    /// The local socket address we're bound to.
    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_local_addr() {
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:9000").unwrap();
        let addr = sink.local_addr().unwrap();
        assert_eq!(addr.ip().to_string(), "127.0.0.1");
        assert!(addr.port() > 0);
    }

    #[test]
    fn round_trip_through_loopback() {
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        sink.send_float("/test/value", 0.5).unwrap();
        let mut buf = [0u8; 1024];
        let (n, _) = recv.recv_from(&mut buf).unwrap();
        let pkt = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt.1 else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/test/value");
        match &m.args[0] {
            rosc::OscType::Float(f) => assert!((*f - 0.5).abs() < f32::EPSILON),
            other => panic!("expected float, got {other:?}"),
        }
    }

    #[test]
    fn osc_message_packet_round_trip() {
        // Encode a message via OscPacket, decode it, and verify
        // address + value survive intact (no UDP in the loop).
        let msg = OscMessage {
            addr: "/test".to_owned(),
            args: vec![rosc::OscType::Float(0.5)],
        };
        let packet = rosc::OscPacket::Message(msg);
        let buf = rosc::encoder::encode(&packet).unwrap();
        let decoded = rosc::decoder::decode_udp(&buf).unwrap().1;
        let rosc::OscPacket::Message(m) = decoded else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/test");
        match &m.args[0] {
            rosc::OscType::Float(f) => assert!((*f - 0.5).abs() < f32::EPSILON),
            other => panic!("expected float, got {other:?}"),
        }
    }

    #[test]
    fn udp_send_to_localhost_delivers_bytes() {
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        let msg = OscMessage {
            addr: "/x".to_owned(),
            args: vec![rosc::OscType::Int(42)],
        };
        sink.send(msg).unwrap();
        let mut buf = [0u8; 1024];
        let (n, _from) = recv.recv_from(&mut buf).unwrap();
        assert!(n > 0);
        let (_rest, pkt) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/x");
        assert!(matches!(m.args[0], rosc::OscType::Int(42)));
    }

    #[test]
    fn many_sends_in_burst_no_panic() {
        // OscSink does not use a bounded SPSC ring; it serialises
        // and writes synchronously per `send` call. The closest
        // analogue to the MIDI SPSC tests is a burst that exercises
        // many serialise + send_to round trips back to back without
        // anyone listening (the kernel drops them at the socket
        // buffer boundary, but `send_to` returns Ok).
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:1").unwrap();
        for i in 0..256 {
            let _ = sink.send_float("/burst", i as f32);
        }
    }

    #[test]
    fn drop_sink_does_not_panic() {
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:9999").unwrap();
        let _ = sink.send_float("/x", 1.0);
        drop(sink);
    }
}

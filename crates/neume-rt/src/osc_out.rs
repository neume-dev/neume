//! Real-time OSC output via `rosc` + UDP.
//!
//! [`OscSink`] owns a UDP socket bound to an ephemeral local port and
//! pointed at one remote address. Audio threads push [`OscMessage`]
//! values into a lock-free bounded channel; a dedicated OSC sender
//! thread drains the channel, serialises each message into an OSC
//! packet, and writes it to the socket. Encoding and the blocking
//! `send_to` syscall run on the sender thread, never on the caller.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use rosc::OscMessage;

/// OSC sink: one outbound UDP socket pointed at one remote, driven by
/// a dedicated sender thread.
pub struct OscSink {
    sender: crossbeam_channel::Sender<OscCommand>,
    /// Local address the sender thread's socket is bound to.
    local: SocketAddr,
    /// Set to `true` to ask the sender thread to exit; joined in
    /// `Drop`.
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

enum OscCommand {
    Owned(OscMessage),
    Float { address: &'static str, value: f32 },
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
    /// Send buffer full or the sender thread terminated.
    #[error("send buffer is full or receiver dropped")]
    SendFailed,
}

impl OscSink {
    /// Bind a UDP socket on `local` and target `remote`. Use
    /// `0.0.0.0:0` for `local` to pick an ephemeral port.
    pub fn open(local: &str, remote: &str) -> Result<Self, OscError> {
        let socket = UdpSocket::bind(local)?;
        let target: SocketAddr = remote.parse().map_err(|e: std::net::AddrParseError| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string())
        })?;
        let local_addr = socket.local_addr()?;
        Self::spawn(socket, target, local_addr)
    }

    /// Spawn the sender thread around `socket` targeting `target`.
    /// Returns a sink whose `send` posts to the thread.
    fn spawn(socket: UdpSocket, target: SocketAddr, local: SocketAddr) -> Result<Self, OscError> {
        let (tx, rx) = crossbeam_channel::bounded::<OscCommand>(4096);
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let join = std::thread::Builder::new()
            .name("neume-osc-tx".to_owned())
            .spawn(move || {
                while !shutdown_clone.load(Ordering::SeqCst) {
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(command) => {
                            let message = match command {
                                OscCommand::Owned(message) => message,
                                OscCommand::Float { address, value } => OscMessage {
                                    addr: address.to_owned(),
                                    args: vec![rosc::OscType::Float(value)],
                                },
                            };
                            let packet = rosc::OscPacket::Message(message);
                            if let Ok(buf) = rosc::encoder::encode(&packet) {
                                let _ = socket.send_to(&buf, target);
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|_| OscError::SendFailed)?;
        Ok(Self {
            sender: tx,
            local,
            shutdown,
            join: Some(join),
        })
    }

    /// Enqueue an OSC message for the sender thread. Non-blocking:
    /// returns [`OscError::SendFailed`] if the buffer is full or the
    /// sender thread has terminated. Encoding and the `send_to`
    /// syscall run on the sender thread.
    pub fn send(&self, message: OscMessage) -> Result<(), OscError> {
        self.sender
            .try_send(OscCommand::Owned(message))
            .map_err(|_| OscError::SendFailed)
    }

    /// Convenience: emit `/address f` with a single `f32` argument.
    pub fn send_float(&self, address: &str, value: f32) -> Result<(), OscError> {
        self.send(OscMessage {
            addr: address.to_owned(),
            args: vec![rosc::OscType::Float(value)],
        })
    }

    /// Enqueue a float message whose process-lifetime address was interned
    /// before entering the audio thread. The caller performs no allocation;
    /// the sender thread materializes the owned OSC packet.
    pub fn send_float_interned(&self, address: &'static str, value: f32) -> Result<(), OscError> {
        self.sender
            .try_send(OscCommand::Float { address, value })
            .map_err(|_| OscError::SendFailed)
    }

    /// The local socket address the sender thread is bound to.
    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        Ok(self.local)
    }
}

impl Drop for OscSink {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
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
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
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
    fn burst_posts_without_blocking_and_delivers() {
        // Posting a back-to-back burst never blocks the caller: each
        // `send` is a non-blocking channel push handed off to the
        // sender thread. Point at a live loopback listener and confirm
        // the sender thread still encodes and delivers the messages.
        let recv = UdpSocket::bind("127.0.0.1:0").unwrap();
        let recv_addr = recv.local_addr().unwrap();
        recv.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let sink = OscSink::open("127.0.0.1:0", &recv_addr.to_string()).unwrap();
        for i in 0..64 {
            sink.send_float("/burst", i as f32).unwrap();
        }
        // Drain what the sender thread delivered and confirm the
        // address/args of the first packet decode correctly. Some
        // datagrams may be dropped at the socket buffer boundary, but
        // at least one should arrive and decode.
        let mut buf = [0u8; 1024];
        let (n, _) = recv.recv_from(&mut buf).unwrap();
        let (_rest, pkt) = rosc::decoder::decode_udp(&buf[..n]).unwrap();
        let rosc::OscPacket::Message(m) = pkt else {
            panic!("expected message");
        };
        assert_eq!(m.addr, "/burst");
        assert!(matches!(m.args[0], rosc::OscType::Float(_)));
    }

    #[test]
    fn send_is_non_blocking_when_no_listener() {
        // With no one listening, `send_to` on the sender thread hits
        // the socket buffer boundary but the caller-side `send` is a
        // bounded channel push and returns immediately. A large burst
        // must not block or panic on the caller thread.
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:1").unwrap();
        for i in 0..256 {
            let _ = sink.send_float("/burst", i as f32);
        }
    }

    #[test]
    fn drop_sink_joins_sender_thread() {
        // Dropping the sink signals shutdown and joins the sender
        // thread cleanly with no leaked thread and no panic.
        let sink = OscSink::open("127.0.0.1:0", "127.0.0.1:9999").unwrap();
        let _ = sink.send_float("/x", 1.0);
        drop(sink);
    }
}

//! Universal Device Inquiry (UDI) SysEx codec.
//!
//! The MIDI 1.0 *Universal Device Inquiry* is the standard SysEx
//! handshake every modern MIDI device answers: the host emits a
//! fixed 6-byte request and the device replies with a 15- or
//! 17-byte payload that identifies its manufacturer, family,
//! family member, and firmware version.
//!
//! Request bytes (host -> device):
//!
//! ```text
//! F0 7E <device_id> 06 01 F7
//! ```
//!
//! The reply (device -> host) is:
//!
//! ```text
//! F0 7E <device_id> 06 02 <mfg ...> <family lo> <family hi>
//!                          <member lo> <member hi> <ver1> <ver2>
//!                          <ver3> <ver4> F7
//! ```
//!
//! For Universal Manufacturer ID (a single `0x00..0x7F` byte) the
//! reply is 15 bytes; extended manufacturer IDs occupy three bytes
//! and shift the family / member / version offsets by two. Both
//! shapes are supported by [`parse_universal_device_inquiry`].
//!
//! This module is pure: it never touches MIDI I/O.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors raised by [`parse_universal_device_inquiry`] and
/// [`universal_device_inquiry_request`].
#[derive(Debug, Error)]
pub enum UdiError {
    /// `device_id` was outside the legal `0..=127` range.
    #[error("device_id must be in 0..=127; got {0}")]
    BadDeviceId(i32),
    /// Reply was shorter than the smallest legal payload.
    #[error("UDI reply too short ({0} bytes; min 15)")]
    TooShort(usize),
    /// Reply was missing F0 / F7 framing.
    #[error("UDI reply must be wrapped in F0 ... F7")]
    MissingFraming,
    /// Reply did not carry the universal-non-real-time header.
    #[error("expected universal non-realtime header 0x7E; got 0x{0:02x}")]
    NotUniversal(u8),
    /// Sub-id sequence didn't match a UDI reply.
    #[error("expected sub-ids 06 02 (UDI reply); got 0x{0:02x} 0x{1:02x}")]
    NotUdiReply(u8, u8),
    /// Extended-manufacturer reply was truncated.
    #[error("UDI reply with extended manufacturer ID needs 17+ bytes")]
    ExtendedTooShort,
    /// Reply was truncated before family / member / version.
    #[error("UDI reply truncated before family/member/version")]
    TruncatedAfterMfg,
}

/// Manufacturer identifier from a UDI reply: a single byte for
/// short IDs, or three bytes (with a leading `0x00`) for extended
/// IDs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "bytes")]
pub enum ManufacturerId {
    /// Single-byte ID in `0x01..=0x7F`.
    #[serde(rename = "short")]
    Short(u8),
    /// Three-byte ID starting with `0x00`.
    #[serde(rename = "extended")]
    Extended([u8; 3]),
}

impl ManufacturerId {
    /// Bytes as a slice; one or three bytes long.
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            ManufacturerId::Short(b) => std::slice::from_ref(b),
            ManufacturerId::Extended(bs) => bs,
        }
    }
}

/// Parsed Universal Device Inquiry reply.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UDIInfo {
    /// SysEx device id from the reply (`0x7F` for broadcast).
    pub device_id: u8,
    /// MIDI manufacturer identifier.
    pub manufacturer_id: ManufacturerId,
    /// Device family code (14-bit, LSB-first encoded).
    pub family: u16,
    /// Family-member code (14-bit, LSB-first encoded).
    pub family_member: u16,
    /// Four-byte firmware version exactly as the device reports it.
    pub firmware_version: [u8; 4],
}

/// Build the 6-byte UDI request to broadcast to `device_id`.
///
/// `device_id = 0x7F` (the default) is the broadcast id every
/// device replies to. Returns `Err` if `device_id` is outside
/// `0..=127`.
pub fn universal_device_inquiry_request(device_id: u8) -> Result<[u8; 6], UdiError> {
    if device_id > 0x7F {
        return Err(UdiError::BadDeviceId(i32::from(device_id)));
    }
    Ok([0xF0, 0x7E, device_id, 0x06, 0x01, 0xF7])
}

/// Decode a Universal Device Inquiry reply payload. Accepts both
/// the 15-byte single-byte-manufacturer form and the 17-byte
/// extended-manufacturer form.
pub fn parse_universal_device_inquiry(reply: &[u8]) -> Result<UDIInfo, UdiError> {
    if reply.len() < 15 {
        return Err(UdiError::TooShort(reply.len()));
    }
    if reply[0] != 0xF0 || *reply.last().expect("len >= 15") != 0xF7 {
        return Err(UdiError::MissingFraming);
    }
    if reply[1] != 0x7E {
        return Err(UdiError::NotUniversal(reply[1]));
    }
    if reply[3] != 0x06 || reply[4] != 0x02 {
        return Err(UdiError::NotUdiReply(reply[3], reply[4]));
    }

    let device_id = reply[2];
    let mut cursor = 5;

    let manufacturer = if reply[cursor] == 0x00 {
        if reply.len() < 17 {
            return Err(UdiError::ExtendedTooShort);
        }
        let m = ManufacturerId::Extended([reply[cursor], reply[cursor + 1], reply[cursor + 2]]);
        cursor += 3;
        m
    } else {
        let m = ManufacturerId::Short(reply[cursor]);
        cursor += 1;
        m
    };

    if cursor + 8 + 1 > reply.len() {
        return Err(UdiError::TruncatedAfterMfg);
    }

    let family = u16::from(reply[cursor]) | (u16::from(reply[cursor + 1]) << 7);
    let family_member = u16::from(reply[cursor + 2]) | (u16::from(reply[cursor + 3]) << 7);
    let firmware_version = [
        reply[cursor + 4],
        reply[cursor + 5],
        reply[cursor + 6],
        reply[cursor + 7],
    ];

    Ok(UDIInfo {
        device_id,
        manufacturer_id: manufacturer,
        family,
        family_member,
        firmware_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_for_broadcast_is_six_bytes() {
        let r = universal_device_inquiry_request(0x7F).unwrap();
        assert_eq!(r, [0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]);
    }

    #[test]
    fn request_rejects_oob_device_id() {
        assert!(universal_device_inquiry_request(0x80).is_err());
    }

    #[test]
    fn parses_extended_manufacturer_reply() {
        // Same fixture used by the canonical fixture:
        // f07e000602001920000c001a0001000ff7
        let reply = [
            0xF0, 0x7E, 0x00, 0x06, 0x02, 0x00, 0x19, 0x20, 0x00, 0x0C, 0x00, 0x1A, 0x00, 0x01,
            0x00, 0x0F, 0xF7,
        ];
        let info = parse_universal_device_inquiry(&reply).unwrap();
        assert_eq!(info.device_id, 0x00);
        assert_eq!(
            info.manufacturer_id,
            ManufacturerId::Extended([0x00, 0x19, 0x20])
        );
        // MIDI 14-bit LSB-first encoding: lo | (hi << 7).
        // Bytes [00, 0C] -> 0 | (12 << 7) = 1536.
        assert_eq!(info.family, 1536);
        assert_eq!(info.family_member, 3328);
        assert_eq!(info.firmware_version, [0, 1, 0, 15]);
    }

    #[test]
    fn parses_short_manufacturer_reply() {
        // Single-byte manufacturer 0x41 (Roland).
        let reply = [
            0xF0, 0x7E, 0x10, 0x06, 0x02, 0x41, 0x42, 0x00, 0x05, 0x00, 0x01, 0x02, 0x03, 0x04,
            0xF7,
        ];
        let info = parse_universal_device_inquiry(&reply).unwrap();
        assert_eq!(info.manufacturer_id, ManufacturerId::Short(0x41));
        assert_eq!(info.family, 0x42);
        assert_eq!(info.family_member, 5);
        assert_eq!(info.firmware_version, [1, 2, 3, 4]);
    }

    #[test]
    fn missing_framing_raises() {
        let reply = [0; 15];
        assert!(matches!(
            parse_universal_device_inquiry(&reply),
            Err(UdiError::MissingFraming)
        ));
    }

    #[test]
    fn wrong_sub_id_raises() {
        let reply = [
            0xF0, 0x7E, 0x00, 0x06, 0x01, // 06 01 = request, not reply
            0x41, 0x42, 0x00, 0x05, 0x00, 0x01, 0x02, 0x03, 0x04, 0xF7,
        ];
        assert!(matches!(
            parse_universal_device_inquiry(&reply),
            Err(UdiError::NotUdiReply(0x06, 0x01))
        ));
    }
}

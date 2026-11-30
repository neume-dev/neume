//! Stable, domain-separated semantic identity.
//!
//! [`SemanticId`] names semantic values independently of collection position,
//! source formatting, allocation address, or process-local hash seeds. Callers
//! first encode identity-relevant values with [`CanonicalBytes`], then mint a
//! root identity with [`SemanticId::from_content`] or a child identity with
//! [`SemanticId::from_parent`].
//!
//! The byte-level contract is versioned. Version 1 uses SHA-256 over a fixed
//! protocol marker, an explicit content/parent mode, a domain label, an
//! optional parent digest, and a length-framed canonical payload. Typed
//! semantic crates should assign a distinct, stable [`IdentityDomain`] to each
//! public ID kind.

use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

const PROTOCOL_V1: &[u8] = b"neume.semantic-id.v1";
const TEXT_PREFIX_V1: &str = "sid1:";
const DIGEST_BYTES: usize = 32;
const HEX_BYTES: usize = DIGEST_BYTES * 2;

/// A stable namespace used to separate otherwise identical semantic payloads.
///
/// Domain labels form part of the persistent identity contract and therefore
/// must not be renamed casually. Labels are static so identity-defining code
/// cannot derive them from mutable runtime configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdentityDomain(&'static str);

impl IdentityDomain {
    /// Construct a non-empty static domain label.
    ///
    /// # Panics
    ///
    /// Panics when `label` is empty.
    #[must_use]
    pub const fn new(label: &'static str) -> Self {
        assert!(
            !label.is_empty(),
            "semantic identity domain must not be empty"
        );
        Self(label)
    }

    /// Return the persistent domain label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        self.0
    }
}

/// Canonically framed bytes used as semantic identity input.
///
/// Every field is encoded as the length of its name, the name bytes, the
/// length of its value, and the value bytes. Lengths are unsigned 64-bit
/// big-endian integers. Consequently, fields such as `("ab", "c")` and
/// `("a", "bc")` cannot collide through concatenation.
///
/// Field order is significant. Callers representing unordered data must sort
/// it by a semantic key before appending fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CanonicalBytes(Vec<u8>);

impl CanonicalBytes {
    /// Construct an empty canonical payload.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Append a named byte field.
    ///
    /// # Panics
    ///
    /// Panics when `name` is empty.
    pub fn push_bytes(&mut self, name: &str, value: &[u8]) {
        assert!(!name.is_empty(), "canonical field name must not be empty");
        push_frame(&mut self.0, name.as_bytes());
        push_frame(&mut self.0, value);
    }

    /// Append a named UTF-8 string field.
    pub fn push_str(&mut self, name: &str, value: &str) {
        self.push_bytes(name, value.as_bytes());
    }

    /// Append a named unsigned 64-bit integer in big-endian form.
    pub fn push_u64(&mut self, name: &str, value: u64) {
        self.push_bytes(name, &value.to_be_bytes());
    }

    /// Append a named signed 64-bit integer in big-endian form.
    pub fn push_i64(&mut self, name: &str, value: i64) {
        self.push_bytes(name, &value.to_be_bytes());
    }

    /// Append a named Boolean as one canonical byte.
    pub fn push_bool(&mut self, name: &str, value: bool) {
        self.push_bytes(name, &[u8::from(value)]);
    }

    /// Append a named semantic identity as its raw 32-byte digest.
    pub fn push_id(&mut self, name: &str, value: SemanticId) {
        self.push_bytes(name, value.as_bytes());
    }

    /// Return the complete canonical byte sequence.
    #[must_use]
    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// Consume the builder and return the complete canonical byte sequence.
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

fn push_frame(target: &mut Vec<u8>, value: &[u8]) {
    let length = u64::try_from(value.len()).expect("field length must fit u64");
    target.extend_from_slice(&length.to_be_bytes());
    target.extend_from_slice(value);
}

/// A stable 256-bit semantic identity.
///
/// The identity is deterministic for a domain, derivation mode, optional
/// parent, and canonical payload. It is deliberately opaque: collection
/// indices and source locations cannot be recovered from it and should not be
/// supplied as payload fields unless they are genuinely semantic.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticId([u8; DIGEST_BYTES]);

impl SemanticId {
    /// Mint a root identity from domain-separated canonical content.
    #[must_use]
    pub fn from_content(domain: IdentityDomain, canonical: &CanonicalBytes) -> Self {
        Self::hash_v1(domain, None, canonical.as_slice())
    }

    /// Mint a child identity from a parent and domain-separated content.
    #[must_use]
    pub fn from_parent(domain: IdentityDomain, parent: Self, canonical: &CanonicalBytes) -> Self {
        Self::hash_v1(domain, Some(parent), canonical.as_slice())
    }

    /// Mint a root identity from an already canonical byte slice.
    ///
    /// Prefer [`CanonicalBytes`] for composite inputs. This entry point exists
    /// for callers whose semantic format already specifies a canonical byte
    /// encoding.
    #[must_use]
    pub fn from_canonical_slice(domain: IdentityDomain, canonical: &[u8]) -> Self {
        Self::hash_v1(domain, None, canonical)
    }

    /// Mint a child identity from a parent and an already canonical byte slice.
    ///
    /// Prefer [`CanonicalBytes`] for composite inputs.
    #[must_use]
    pub fn from_parent_canonical_slice(
        domain: IdentityDomain,
        parent: Self,
        canonical: &[u8],
    ) -> Self {
        Self::hash_v1(domain, Some(parent), canonical)
    }

    fn hash_v1(domain: IdentityDomain, parent: Option<Self>, canonical: &[u8]) -> Self {
        let mut hash = Sha256::new();
        push_hash_frame(&mut hash, PROTOCOL_V1);
        hash.update([u8::from(parent.is_some())]);
        push_hash_frame(&mut hash, domain.label().as_bytes());
        if let Some(parent) = parent {
            push_hash_frame(&mut hash, parent.as_bytes());
        }
        push_hash_frame(&mut hash, canonical);
        Self(hash.finalize().into())
    }

    /// Return the raw 32-byte digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; DIGEST_BYTES] {
        &self.0
    }

    /// Construct an identity from a raw 32-byte digest.
    ///
    /// This does not perform semantic hashing. It is intended for protocol
    /// adapters that have already validated a stored digest.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; DIGEST_BYTES]) -> Self {
        Self(bytes)
    }

    /// Parse exactly 64 lowercase hexadecimal digest characters.
    ///
    /// Typed ID wrappers use this to implement their own readable prefixes.
    ///
    /// # Errors
    ///
    /// Returns [`ParseSemanticIdError`] for the wrong length, uppercase text,
    /// or a non-hexadecimal byte.
    pub fn from_hex(hex: &str) -> Result<Self, ParseSemanticIdError> {
        if hex.len() != HEX_BYTES {
            return Err(ParseSemanticIdError::InvalidLength {
                expected: HEX_BYTES,
                actual: hex.len(),
            });
        }
        let mut bytes = [0_u8; DIGEST_BYTES];
        for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
            let high = decode_hex(pair[0]).ok_or(ParseSemanticIdError::InvalidHex {
                index: index * 2,
                byte: pair[0],
            })?;
            let low = decode_hex(pair[1]).ok_or(ParseSemanticIdError::InvalidHex {
                index: index * 2 + 1,
                byte: pair[1],
            })?;
            bytes[index] = (high << 4) | low;
        }
        Ok(Self(bytes))
    }

    fn write_hex(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

fn push_hash_frame(hash: &mut Sha256, value: &[u8]) {
    let length = u64::try_from(value.len()).expect("identity input length must fit u64");
    hash.update(length.to_be_bytes());
    hash.update(value);
}

const fn decode_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for SemanticId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(TEXT_PREFIX_V1)?;
        self.write_hex(formatter)
    }
}

impl fmt::Debug for SemanticId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl FromStr for SemanticId {
    type Err = ParseSemanticIdError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let payload = value
            .strip_prefix(TEXT_PREFIX_V1)
            .ok_or(ParseSemanticIdError::InvalidPrefix)?;
        Self::from_hex(payload)
    }
}

impl Serialize for SemanticId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SemanticId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

/// Failure to parse the strict textual form of a [`SemanticId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseSemanticIdError {
    /// The text did not begin with the versioned `sid1:` prefix.
    #[error("semantic ID must begin with `sid1:`")]
    InvalidPrefix,
    /// The hexadecimal digest had the wrong byte length.
    #[error("semantic ID digest must contain {expected} characters, got {actual}")]
    InvalidLength {
        /// Required number of hexadecimal characters.
        expected: usize,
        /// Observed number of bytes.
        actual: usize,
    },
    /// A digest byte was not lowercase hexadecimal.
    #[error("semantic ID has invalid lowercase hexadecimal byte 0x{byte:02x} at index {index}")]
    InvalidHex {
        /// Zero-based byte index in the digest text.
        index: usize,
        /// Invalid input byte.
        byte: u8,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTITY: IdentityDomain = IdentityDomain::new("neume.test.entity.v1");
    const REGION: IdentityDomain = IdentityDomain::new("neume.test.region.v1");

    fn note_payload(pitch: &str, duration: u64) -> CanonicalBytes {
        let mut bytes = CanonicalBytes::new();
        bytes.push_str("pitch", pitch);
        bytes.push_u64("duration", duration);
        bytes
    }

    #[test]
    fn equal_inputs_reproduce_root_and_parent_ids() {
        let payload = note_payload("C4", 480);
        let root = SemanticId::from_content(ENTITY, &payload);
        assert_eq!(root, SemanticId::from_content(ENTITY, &payload));
        assert_eq!(
            root.to_string(),
            "sid1:38d2737fe53abe375b7f26ea26188d71ec4aa0697b337165c5e19f0c596388a1"
        );

        let child = SemanticId::from_parent(REGION, root, &payload);
        assert_eq!(child, SemanticId::from_parent(REGION, root, &payload));
    }

    #[test]
    fn domains_modes_and_parents_are_separated() {
        let payload = note_payload("C4", 480);
        let other = note_payload("D4", 480);
        let root = SemanticId::from_content(ENTITY, &payload);
        let other_root = SemanticId::from_content(ENTITY, &other);

        assert_ne!(root, SemanticId::from_content(REGION, &payload));
        assert_ne!(root, SemanticId::from_parent(ENTITY, root, &payload));
        assert_ne!(
            SemanticId::from_parent(REGION, root, &payload),
            SemanticId::from_parent(REGION, other_root, &payload)
        );
    }

    #[test]
    fn canonical_fields_are_unambiguous() {
        let mut left = CanonicalBytes::new();
        left.push_str("ab", "c");
        let mut right = CanonicalBytes::new();
        right.push_str("a", "bc");

        assert_ne!(left, right);
        assert_ne!(
            SemanticId::from_content(ENTITY, &left),
            SemanticId::from_content(ENTITY, &right)
        );
    }

    #[test]
    fn text_and_serde_round_trip_strictly() {
        let id = SemanticId::from_content(ENTITY, &note_payload("C4", 480));
        let text = id.to_string();
        assert_eq!(text.len(), TEXT_PREFIX_V1.len() + HEX_BYTES);
        assert_eq!(text.parse::<SemanticId>().unwrap(), id);

        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(serde_json::from_str::<SemanticId>(&json).unwrap(), id);

        assert_eq!(
            text.to_ascii_uppercase().parse::<SemanticId>(),
            Err(ParseSemanticIdError::InvalidPrefix)
        );
        let uppercase_digest = format!(
            "{TEXT_PREFIX_V1}{}",
            text.strip_prefix(TEXT_PREFIX_V1)
                .unwrap()
                .to_ascii_uppercase()
        );
        assert!(matches!(
            uppercase_digest.parse::<SemanticId>(),
            Err(ParseSemanticIdError::InvalidHex { .. })
        ));
        assert_eq!(
            format!("{TEXT_PREFIX_V1}abc").parse::<SemanticId>(),
            Err(ParseSemanticIdError::InvalidLength {
                expected: HEX_BYTES,
                actual: 3,
            })
        );
    }
}

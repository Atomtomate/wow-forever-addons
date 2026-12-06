//! The device key: an Ed25519 key pair made once per link, stored by [`crate::config`] and used
//! to sign requests by [`crate::hub`].
//!
//! The private key is stored as a PEM file holding a PKCS#8 version 0 structure, 48 bytes of DER
//! (a fixed 16-byte header and the 32-byte seed), which is what Go's `x509.MarshalPKCS8PrivateKey`
//! writes; the writer here is byte for byte the same and the reader accepts what Go's parser
//! accepts (any PEM label, CRLF line ends, text around the block, PKCS#8 version 1 with its extra
//! public-key field). Seeds come from a [`KeySource`], so tests can fix them; the real source is
//! the operating system's random generator. A [`DeviceKey`] never prints its secret.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use std::fmt;

/// Length of an Ed25519 seed in bytes.
pub const SEED_LEN: usize = 32;

/// Fixed DER header of a PKCS#8 Ed25519 private key; the 32 seed bytes follow it.
const PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];
/// DER of the algorithm identifier for Ed25519 (OID 1.3.101.112), without parameters.
const ED25519_OID: [u8; 5] = [0x06, 0x03, 0x2b, 0x65, 0x70];

/// Why a key could not be made, read or written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    /// The file is not a PEM block with valid base64.
    #[error("device.key is not a PEM file")]
    NotPem,
    /// The PEM holds something that is not a PKCS#8 Ed25519 private key.
    #[error("device.key is not an Ed25519 key")]
    NotEd25519,
    /// The operating system could not supply random bytes.
    #[error("no random numbers available: {0}")]
    Random(String),
}

/// An Ed25519 key pair for one device.
pub struct DeviceKey(SigningKey);

impl fmt::Debug for DeviceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceKey(..)")
    }
}

impl DeviceKey {
    /// The key pair with this seed.
    pub fn from_seed(seed: &[u8; SEED_LEN]) -> Self {
        Self(SigningKey::from_bytes(seed))
    }

    /// The public key, standard base64 with padding, as `public_key` in the link request.
    pub fn public_b64(&self) -> String {
        STANDARD.encode(self.0.verifying_key().to_bytes())
    }

    /// The 64-byte signature of `msg`.
    pub fn sign(&self, msg: &[u8]) -> [u8; 64] {
        self.0.sign(msg).to_bytes()
    }

    /// The seed, for tests that compare keys. Not for logging.
    pub fn seed(&self) -> [u8; SEED_LEN] {
        self.0.to_bytes()
    }

    /// The PEM text `device.key` holds.
    pub fn to_pem(&self) -> String {
        let mut der = PKCS8_PREFIX.to_vec();
        der.extend_from_slice(&self.0.to_bytes());
        let b64 = STANDARD.encode(&der);
        let mut out = String::from("-----BEGIN PRIVATE KEY-----\n");
        for line in b64.as_bytes().chunks(64) {
            out.push_str(&String::from_utf8_lossy(line));
            out.push('\n');
        }
        out.push_str("-----END PRIVATE KEY-----\n");
        out
    }

    /// Read a key from PEM text as Go's `pem.Decode` and `x509.ParsePKCS8PrivateKey` would.
    pub fn from_pem(text: &str) -> Result<Self, KeyError> {
        let der = pem_block(text).ok_or(KeyError::NotPem)?;
        let seed = pkcs8_ed25519_seed(&der).ok_or(KeyError::NotEd25519)?;
        Ok(Self::from_seed(&seed))
    }
}

/// Where new seeds come from. `Send + Sync`: the source is shared by every holder.
pub trait KeySource: Send + Sync {
    /// 32 fresh random bytes.
    fn new_seed(&self) -> Result<[u8; SEED_LEN], KeyError>;
}

/// The operating system's random generator.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsKeys;

impl KeySource for OsKeys {
    fn new_seed(&self) -> Result<[u8; SEED_LEN], KeyError> {
        let mut seed = [0u8; SEED_LEN];
        getrandom::fill(&mut seed).map_err(|e| KeyError::Random(e.to_string()))?;
        Ok(seed)
    }
}

/// The bytes of the first PEM block that decodes, whatever its label (Go does not check it).
fn pem_block(text: &str) -> Option<Vec<u8>> {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    const DASHES: &str = "-----";
    let mut rest = text;
    loop {
        // A block starts at the beginning of the text or of a line.
        let start = if rest.starts_with(BEGIN) {
            0
        } else {
            rest.find(&format!("\n{BEGIN}"))? + 1
        };
        let after = &rest[start..];
        let (type_line, body_start) = match after.find('\n') {
            Some(i) => (&after[..i], &after[i + 1..]),
            None => (after, ""),
        };
        let type_line = type_line.trim_end_matches([' ', '\t', '\r']);
        if let Some(label) = type_line.strip_prefix(BEGIN).and_then(|l| l.strip_suffix(DASHES))
            && let Some(data) = block_body(body_start, label, END, DASHES)
        {
            return Some(data);
        }
        rest = after.get(BEGIN.len()..)?;
    }
}

/// The decoded body of a block whose END line is `-----END <label>-----`, if there is one.
fn block_body(body_start: &str, label: &str, end: &str, dashes: &str) -> Option<Vec<u8>> {
    let end_at = if body_start.starts_with(end) {
        0
    } else {
        body_start.find(&format!("\n{end}"))? + 1
    };
    let trailer = body_start[end_at..]
        .strip_prefix(end)?
        .strip_prefix(label)?
        .strip_prefix(dashes)?;
    let rest_of_line = trailer.split('\n').next().unwrap_or("");
    if !rest_of_line.trim_end_matches([' ', '\t', '\r']).is_empty() {
        return None;
    }
    if body_start[..end_at].contains(':') {
        // Encapsulated headers (`Proc-Type: ...`) are not written by anything that makes this file.
        return None;
    }
    let clean: String = body_start[..end_at]
        .chars()
        .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
        .collect();
    STANDARD.decode(clean.as_bytes()).ok()
}

/// One DER element: its tag, its content and what follows it. Definite lengths only.
fn tlv(buf: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = buf.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (len, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let n = usize::from(first & 0x7f);
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        let len = rest[..n].iter().fold(0usize, |a, &b| (a << 8) | usize::from(b));
        (len, &rest[n..])
    };
    if rest.len() < len {
        return None;
    }
    Some((tag, &rest[..len], &rest[len..]))
}

/// The seed of a PKCS#8 Ed25519 private key; fields after the key (attributes, public key) and
/// bytes after the structure are ignored, as Go's parser ignores them.
fn pkcs8_ed25519_seed(der: &[u8]) -> Option<[u8; SEED_LEN]> {
    let (tag, seq, _) = tlv(der)?;
    if tag != 0x30 {
        return None;
    }
    let (tag, _version, rest) = tlv(seq)?;
    if tag != 0x02 {
        return None;
    }
    let (tag, alg, rest) = tlv(rest)?;
    if tag != 0x30 || alg != ED25519_OID {
        return None;
    }
    let (tag, key, _) = tlv(rest)?;
    if tag != 0x04 {
        return None;
    }
    let (tag, seed, _) = tlv(key)?;
    if tag != 0x04 {
        return None;
    }
    seed.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract_seed() -> [u8; 32] {
        let mut s = [0u8; 32];
        for (i, b) in s.iter_mut().enumerate() {
            *b = u8::try_from(i).unwrap_or(0);
        }
        s
    }

    #[test]
    fn contract_public_key() {
        let k = DeviceKey::from_seed(&contract_seed());
        assert_eq!(k.public_b64(), "A6EHv/POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg=");
    }

    #[test]
    fn pem_round_trip_and_shape() {
        let k = DeviceKey::from_seed(&contract_seed());
        let pem = k.to_pem();
        assert!(pem.starts_with("-----BEGIN PRIVATE KEY-----\n"));
        assert!(pem.ends_with("-----END PRIVATE KEY-----\n"));
        assert_eq!(DeviceKey::from_pem(&pem).expect("reads back").seed(), contract_seed());
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(DeviceKey::from_pem("hello").unwrap_err(), KeyError::NotPem);
        assert_eq!(
            DeviceKey::from_pem("-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n").unwrap_err(),
            KeyError::NotEd25519
        );
    }

    #[test]
    fn debug_hides_the_secret() {
        let k = DeviceKey::from_seed(&contract_seed());
        assert_eq!(format!("{k:?}"), "DeviceKey(..)");
    }

    #[test]
    fn os_seeds_differ() {
        let a = OsKeys.new_seed().expect("random");
        let b = OsKeys.new_seed().expect("random");
        assert_ne!(a, b);
    }
}

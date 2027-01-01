//! Binary trailer encoding and hashing helpers for `RVSUITE1` payloads.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::PayloadError;

/// Eight-byte magic marker at the start of the 64-byte EOF trailer.
pub(crate) const TRAILER_MAGIC: &[u8; 8] = b"RVSUITE1";

/// Fixed length in bytes of the EOF trailer.
pub(crate) const TRAILER_LEN: u64 = 64;

/// Current payload manifest schema version.
pub(crate) const FORMAT_VERSION: u32 = 1;

/// Decoded 64-byte EOF trailer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Trailer {
    pub(crate) payload_offset: u64,
    pub(crate) manifest_len: u64,
    pub(crate) payload_len: u64,
    pub(crate) manifest_sha256: [u8; 32],
}

impl Trailer {
    pub(crate) fn encode(self) -> [u8; 64] {
        let mut out = [0_u8; 64];
        out[0..8].copy_from_slice(TRAILER_MAGIC);
        out[8..16].copy_from_slice(&self.payload_offset.to_le_bytes());
        out[16..24].copy_from_slice(&self.manifest_len.to_le_bytes());
        out[24..32].copy_from_slice(&self.payload_len.to_le_bytes());
        out[32..64].copy_from_slice(&self.manifest_sha256);
        out
    }

    pub(crate) fn decode(bytes: &[u8; 64], file_len: u64) -> Result<Self, PayloadError> {
        if &bytes[0..8] != TRAILER_MAGIC {
            return Err(PayloadError::new(
                "file does not end with a valid RVSUITE1 payload trailer",
            ));
        }
        let payload_offset = read_u64(&bytes[8..16])?;
        let manifest_len = read_u64(&bytes[16..24])?;
        let payload_len = read_u64(&bytes[24..32])?;
        let mut manifest_sha256 = [0_u8; 32];
        manifest_sha256.copy_from_slice(&bytes[32..64]);

        let expected_len = payload_offset
            .checked_add(payload_len)
            .and_then(|value| value.checked_add(TRAILER_LEN))
            .ok_or_else(|| PayloadError::new("payload trailer lengths overflow u64"))?;
        if expected_len != file_len {
            return Err(PayloadError::new(format!(
                "payload trailer expects file length {expected_len}, but file is {file_len} bytes"
            )));
        }
        if manifest_len == 0 || manifest_len > payload_len {
            return Err(PayloadError::new(format!(
                "invalid payload manifest length {manifest_len} (payload length {payload_len})"
            )));
        }
        Ok(Self {
            payload_offset,
            manifest_len,
            payload_len,
            manifest_sha256,
        })
    }
}

fn read_u64(slice: &[u8]) -> Result<u64, PayloadError> {
    let array: [u8; 8] = slice
        .try_into()
        .map_err(|_| PayloadError::new("invalid trailer integer width"))?;
    Ok(u64::from_le_bytes(array))
}

pub(crate) fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

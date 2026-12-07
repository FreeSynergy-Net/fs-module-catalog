//! Pattern: Value object factory – the SHA-256 of bytes, measured in one place of this module.

use std::fmt::Write;

use fs_kernel_catalogs::TrustRefusal;
use fs_kernel_signing::Digest;
use sha2::{Digest as _, Sha256};

pub(crate) fn measure(bytes: &[u8]) -> Result<Digest, TrustRefusal> {
    let hex = Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    Digest::parse(&hex).map_err(|e| TrustRefusal::Failed(e.0))
}

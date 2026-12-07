//! Pattern: Adapter – `fs-lib-signature` behind the contract `signing`: the keys that are trusted ([`TrustedKeys`]) and the
//! verifier object for detached signatures ([`OpenPgpDetached`]). There is no `OpenPGP` code in this crate.
//!
//! Deliberately not here: catalogs, serials and expiry (`fs-module-catalog`), installing, key storage, signing (release
//! package S-1), and any verifier for unsigned files.
#![deny(missing_docs)]

mod detached;
mod keys;

pub use detached::{MAX_ARTIFACT_BYTES, OpenPgpDetached};
pub use fs_lib_signature::{KeyError, SignatureOutcome};
pub use keys::{MAX_SIGNATURE_BYTES, TrustedKeys};

//! Pattern: Facade – the lib's verifier and its "only these fingerprints" rule as ONE question: "did a trusted key sign this?".

use fs_lib_signature::{
    KeyError, PgpVerifier, SignatureOutcome, SignaturePolicy, SignatureVerifier,
};

/// A detached signature larger than this is not looked at.
pub const MAX_SIGNATURE_BYTES: usize = 64 * 1024;

/// The public keys that are trusted. Revoked and unreadable keys are refused when the set is made.
#[derive(Debug)]
pub struct TrustedKeys {
    verifier: PgpVerifier,
    policy: SignaturePolicy,
}

impl TrustedKeys {
    /// The built-in FreeSynergy release key, pinned by its fingerprint.
    #[must_use]
    pub fn builtin() -> Self {
        Self {
            verifier: PgpVerifier::builtin(),
            policy: SignaturePolicy::default(),
        }
    }

    /// The built-in key and one more armored public key the person chose.
    ///
    /// # Errors
    /// [`KeyError`] for the extra key.
    pub fn builtin_and(extra: &str) -> Result<Self, KeyError> {
        let verifier = PgpVerifier::builtin_and(extra)?;
        let policy = verifier
            .fingerprints()
            .iter()
            .fold(SignaturePolicy::default(), |p, f| p.also_trusting(f));
        Ok(Self { verifier, policy })
    }

    /// Only these armored public keys (another community's own); the built-in key is then NOT trusted.
    ///
    /// # Errors
    /// [`KeyError`] for the first key that is not acceptable.
    pub fn only(keys: &[&str]) -> Result<Self, KeyError> {
        let verifier = PgpVerifier::from_armored(keys)?;
        // No fingerprint is the empty text, so an empty set satisfies nothing.
        let policy = verifier
            .fingerprints()
            .iter()
            .fold(SignaturePolicy::with_fingerprint(""), |p, f| {
                p.also_trusting(f)
            });
        Ok(Self { verifier, policy })
    }

    /// True when no key at all is trusted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.verifier.fingerprints().is_empty()
    }

    /// The fingerprint of the trusted key that signed `data`.
    ///
    /// # Errors
    /// What the check found instead. `Valid` as an error means: a good signature of a key the rule does not trust.
    pub fn signer_of(
        &self,
        data: &[u8],
        signature: Option<&[u8]>,
    ) -> Result<String, SignatureOutcome> {
        if signature.is_some_and(|s| s.len() > MAX_SIGNATURE_BYTES) {
            return Err(SignatureOutcome::Invalid);
        }
        let outcome = self.verifier.verify(data, signature);
        match &outcome {
            SignatureOutcome::Valid { fingerprint } if self.policy.is_satisfied_by(&outcome) => {
                Ok(fingerprint.clone())
            }
            _ => Err(outcome),
        }
    }
}

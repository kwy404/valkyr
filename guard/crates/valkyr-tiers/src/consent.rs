//! The player's tier 3 consent.
//!
//! Consent is per machine user, explicit, revocable at any time and tied
//! to the version of the consent text the player actually saw. When the
//! text changes in a way that matters (new data, new platform behavior),
//! [`CONSENT_TEXT_VERSION`] is bumped and every earlier consent stops
//! counting until the player reads and accepts again.

use serde::{Deserialize, Serialize};

/// Version of the consent screen text. Bump on any material change.
pub const CONSENT_TEXT_VERSION: u32 = 1;

/// Stored consent state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Consent {
    /// The player accepted the kernel sensor.
    pub kernel_opt_in: bool,
    /// Text version that was accepted.
    pub text_version: u32,
    /// Unix seconds of the acceptance (shown back to the player).
    pub accepted_at: u64,
    /// Language the text was shown in.
    pub language: String,
}

impl Consent {
    /// Records an acceptance of the current text.
    pub fn accept(now_unix: u64, language: &str) -> Consent {
        Consent {
            kernel_opt_in: true,
            text_version: CONSENT_TEXT_VERSION,
            accepted_at: now_unix,
            language: language.into(),
        }
    }

    /// Withdraws consent. The agent also stops and uninstalls the sensor.
    pub fn revoke(&mut self) {
        *self = Consent::default();
    }

    /// `true` only for an opt in to the current text version.
    pub fn is_valid(&self) -> bool {
        self.kernel_opt_in && self.text_version == CONSENT_TEXT_VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_no_consent() {
        assert!(!Consent::default().is_valid());
    }

    #[test]
    fn accept_revoke_and_stale_text() {
        let mut c = Consent::accept(10, "pt");
        assert!(c.is_valid());
        c.text_version = CONSENT_TEXT_VERSION + 1;
        assert!(!c.is_valid());
        c.revoke();
        assert_eq!(c, Consent::default());
    }
}

//! Client side admission: may this game start, and with which tiers.

use crate::consent::Consent;
use crate::policy::{GamePolicy, KernelMode, Tier};
use serde::{Deserialize, Serialize};

/// Whether the tier 3 sensor can run on this machine right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "detail", rename_all = "snake_case")]
pub enum SensorAvailability {
    /// Installed and answering.
    Available,
    /// Not installed (the normal state before opt in).
    NotInstalled,
    /// The platform cannot run it (for example BPF LSM disabled on Linux,
    /// missing system extension approval on macOS). Carries a short reason.
    Unsupported(String),
    /// Installed but failed to start or answer.
    Failed(String),
}

/// Result of [`admit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Admission {
    /// The game may start.
    Start {
        /// Highest tier that will run.
        tier: Tier,
        /// The agent arms the kernel sensor for this game.
        arm_kernel: bool,
    },
    /// The game requires tier 3 and the player has not opted in. The
    /// companion shows the consent screen; nothing is installed until the
    /// player accepts.
    NeedsConsent,
    /// The game requires tier 3, the player opted in, but the sensor
    /// cannot run.
    SensorProblem {
        /// Short reason shown to the player.
        reason: String,
    },
    /// The game requires tier 2 but was built without `valkyr-client`.
    ClientMissing,
}

/// Decides how a game starts.
///
/// * The sensor is armed only when the game allows it, the player gave a
///   valid consent, and the sensor is available. It is never armed for a
///   game whose policy is `kernel = "off"`.
/// * A missing sensor only blocks games with `kernel = "required"`.
pub fn admit(
    policy: &GamePolicy,
    has_client: bool,
    consent: &Consent,
    sensor: &SensorAvailability,
) -> Admission {
    if policy.minimum_tier >= Tier::ClientUser && !has_client {
        return Admission::ClientMissing;
    }
    let base = if has_client {
        Tier::ClientUser
    } else {
        Tier::Server
    };
    let can_arm = consent.is_valid() && *sensor == SensorAvailability::Available;
    match policy.kernel {
        KernelMode::Off => Admission::Start {
            tier: base,
            arm_kernel: false,
        },
        KernelMode::Optional => {
            if can_arm {
                Admission::Start {
                    tier: Tier::Kernel,
                    arm_kernel: true,
                }
            } else {
                Admission::Start {
                    tier: base,
                    arm_kernel: false,
                }
            }
        }
        KernelMode::Required => {
            if !consent.is_valid() {
                Admission::NeedsConsent
            } else if can_arm {
                Admission::Start {
                    tier: Tier::Kernel,
                    arm_kernel: true,
                }
            } else {
                let reason = match sensor {
                    SensorAvailability::Available => unreachable!("can_arm covers this"),
                    SensorAvailability::NotInstalled => {
                        "the kernel sensor is not installed".to_string()
                    }
                    SensorAvailability::Unsupported(r) | SensorAvailability::Failed(r) => r.clone(),
                };
                Admission::SensorProblem { reason }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(kernel: KernelMode) -> GamePolicy {
        GamePolicy {
            kernel,
            ..GamePolicy::new("g", "G")
        }
    }

    #[test]
    fn off_never_arms_even_with_consent() {
        let a = admit(
            &game(KernelMode::Off),
            true,
            &Consent::accept(1, "en"),
            &SensorAvailability::Available,
        );
        assert_eq!(
            a,
            Admission::Start {
                tier: Tier::ClientUser,
                arm_kernel: false
            }
        );
    }

    #[test]
    fn optional_arms_only_with_consent_and_sensor() {
        let g = game(KernelMode::Optional);
        let yes = Consent::accept(1, "en");
        assert_eq!(
            admit(&g, true, &yes, &SensorAvailability::Available),
            Admission::Start {
                tier: Tier::Kernel,
                arm_kernel: true
            }
        );
        assert_eq!(
            admit(
                &g,
                true,
                &Consent::default(),
                &SensorAvailability::Available
            ),
            Admission::Start {
                tier: Tier::ClientUser,
                arm_kernel: false
            }
        );
        assert_eq!(
            admit(&g, true, &yes, &SensorAvailability::NotInstalled),
            Admission::Start {
                tier: Tier::ClientUser,
                arm_kernel: false
            }
        );
    }

    #[test]
    fn required_asks_for_consent_then_reports_problems() {
        let g = game(KernelMode::Required);
        assert_eq!(
            admit(
                &g,
                true,
                &Consent::default(),
                &SensorAvailability::Available
            ),
            Admission::NeedsConsent
        );
        let yes = Consent::accept(1, "en");
        assert_eq!(
            admit(
                &g,
                true,
                &yes,
                &SensorAvailability::Unsupported("BPF LSM is disabled".into())
            ),
            Admission::SensorProblem {
                reason: "BPF LSM is disabled".into()
            }
        );
        assert!(matches!(
            admit(&g, true, &yes, &SensorAvailability::NotInstalled),
            Admission::SensorProblem { .. }
        ));
    }

    #[test]
    fn tier_one_games_run_without_client() {
        let mut g = game(KernelMode::Off);
        assert_eq!(
            admit(
                &g,
                false,
                &Consent::default(),
                &SensorAvailability::NotInstalled
            ),
            Admission::ClientMissing
        );
        g.minimum_tier = Tier::Server;
        assert_eq!(
            admit(
                &g,
                false,
                &Consent::default(),
                &SensorAvailability::NotInstalled
            ),
            Admission::Start {
                tier: Tier::Server,
                arm_kernel: false
            }
        );
    }
}

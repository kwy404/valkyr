//! Engine configuration. Every threshold is tunable; defaults suit a
//! typical first or third person shooter and are documented per field.

use crate::aim::AimConfig;
use crate::combat::CombatConfig;
use crate::economy::EconomyConfig;
use crate::info::InfoConfig;
use crate::movement::MovementConfig;
use crate::network::NetworkConfig;
use crate::state::StateConfig;
use crate::trust::TrustConfig;
use crate::visibility::CullConfig;
use serde::{Deserialize, Serialize};

/// Population statistics settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PopulationConfig {
    /// Compare players against their skill bracket at match end.
    pub enabled: bool,
    /// Rating width of one bracket.
    pub bracket_width: f64,
    /// Samples a bracket needs before z scores are used.
    pub min_samples: u64,
    /// Mean of the three most suspicious z scores that fires `stats.outlier`.
    pub outlier_z: f64,
    /// Players above this probability do not feed the baselines.
    pub max_probability_to_learn: f64,
}

impl Default for PopulationConfig {
    fn default() -> Self {
        PopulationConfig {
            enabled: true,
            bracket_width: 250.0,
            min_samples: 40,
            outlier_z: 3.0,
            max_probability_to_learn: 0.3,
        }
    }
}

/// Opt in account level analysis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountConfig {
    /// Smurf detection on young accounts.
    pub smurf: bool,
    /// Behavior based alt account similarity.
    pub alts: bool,
    /// Cosine similarity that reports a possible alt.
    pub alt_similarity: f64,
    /// Matches an account needs before alt comparison.
    pub alt_min_matches: u32,
}

impl Default for AccountConfig {
    fn default() -> Self {
        AccountConfig {
            smurf: false,
            alts: false,
            alt_similarity: 0.97,
            alt_min_matches: 5,
        }
    }
}

/// Full engine configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Movement and view rules.
    pub movement: MovementConfig,
    /// Fire rate, cooldowns, hit validation.
    pub combat: CombatConfig,
    /// Aim forensics.
    pub aim: AimConfig,
    /// Information advantage.
    pub info: InfoConfig,
    /// Network forensics.
    pub network: NetworkConfig,
    /// Economy invariants.
    pub economy: EconomyConfig,
    /// Trust and policy.
    pub trust: TrustConfig,
    /// Visibility parameters, used by culling and line of sight checks.
    pub visibility: CullConfig,
    /// Population statistics.
    pub population: PopulationConfig,
    /// Account level analysis.
    pub accounts: AccountConfig,
    /// Server truth state checks (client claims against server values).
    pub state: StateConfig,
    /// The same rule does not fire twice for one player within this many ms.
    pub flag_cooldown_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            movement: MovementConfig::default(),
            combat: CombatConfig::default(),
            aim: AimConfig::default(),
            info: InfoConfig::default(),
            network: NetworkConfig::default(),
            economy: EconomyConfig::default(),
            trust: TrustConfig::default(),
            visibility: CullConfig::default(),
            population: PopulationConfig::default(),
            accounts: AccountConfig::default(),
            state: StateConfig::default(),
            flag_cooldown_ms: 2000,
        }
    }
}

impl Config {
    /// Parses a configuration from JSON. Missing fields take defaults.
    pub fn from_json(s: &str) -> Result<Config, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Serializes the configuration to pretty JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("config serializes")
    }
}

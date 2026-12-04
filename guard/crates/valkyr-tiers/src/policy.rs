//! The operator's per game tier policy.
//!
//! ```toml
//! [[game]]
//! id = "arena"
//! name = "Arena"
//! minimum_tier = 2          # 1 or 2: tier 2 means the game must send heartbeats
//! kernel = "optional"       # "off", "optional" or "required"
//! kernel_bonus = true       # optional only: lower suspicion floor with tier 3
//! ```
//!
//! `kernel = "required"` means a player who does not opt in cannot join
//! the servers of this game; the client explains why and offers the consent
//! screen. Operators should only require it for competitive queues and
//! keep a casual queue at `optional`.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A protection tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub enum Tier {
    /// Server side detection only.
    Server = 1,
    /// Plus the user mode client.
    ClientUser = 2,
    /// Plus the kernel assisted sensor.
    Kernel = 3,
}

impl From<Tier> for u8 {
    fn from(t: Tier) -> u8 {
        t as u8
    }
}

impl TryFrom<u8> for Tier {
    type Error = String;
    fn try_from(v: u8) -> Result<Tier, String> {
        match v {
            1 => Ok(Tier::Server),
            2 => Ok(Tier::ClientUser),
            3 => Ok(Tier::Kernel),
            _ => Err(format!("tier must be 1, 2 or 3, got {v}")),
        }
    }
}

/// What the operator expects from tier 3 for one game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KernelMode {
    /// The game never arms the sensor, even for players who opted in.
    #[default]
    Off,
    /// Players may opt in; nobody is refused without it.
    Optional,
    /// Only players with an armed sensor are admitted.
    Required,
}

/// Policy of one game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamePolicy {
    /// Stable identifier shared by the game client and server.
    pub id: String,
    /// Display name shown in the companion app.
    pub name: String,
    /// Lowest accepted tier without the kernel: 1 or 2.
    #[serde(default = "default_min")]
    pub minimum_tier: Tier,
    /// Tier 3 expectation.
    #[serde(default)]
    pub kernel: KernelMode,
    /// With `kernel = "optional"`, players with an armed sensor start with
    /// a slightly lower suspicion floor. Off by default so opting out is
    /// never a disadvantage unless the operator says so.
    #[serde(default)]
    pub kernel_bonus: bool,
}

fn default_min() -> Tier {
    Tier::ClientUser
}

/// Policy validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError(pub String);

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PolicyError {}

impl GamePolicy {
    /// A game with tier 2 and no kernel sensor (the default for new games).
    pub fn new(id: &str, name: &str) -> GamePolicy {
        GamePolicy {
            id: id.into(),
            name: name.into(),
            minimum_tier: Tier::ClientUser,
            kernel: KernelMode::Off,
            kernel_bonus: false,
        }
    }

    /// Checks the values.
    pub fn validate(&self) -> Result<(), PolicyError> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !id_ok {
            return Err(PolicyError(format!(
                "game id {:?}: use 1 to 64 letters, digits, dash or underscore",
                self.id
            )));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 80 {
            return Err(PolicyError(format!(
                "game {}: name must be 1 to 80 characters",
                self.id
            )));
        }
        if self.minimum_tier == Tier::Kernel {
            return Err(PolicyError(format!(
                "game {}: minimum_tier is 1 or 2; require tier 3 with kernel = \"required\"",
                self.id
            )));
        }
        if self.kernel_bonus && self.kernel != KernelMode::Optional {
            return Err(PolicyError(format!(
                "game {}: kernel_bonus only applies to kernel = \"optional\"",
                self.id
            )));
        }
        Ok(())
    }

    /// Highest tier this game can use.
    pub fn highest_tier(&self) -> Tier {
        if self.kernel == KernelMode::Off {
            self.minimum_tier.max(Tier::ClientUser)
        } else {
            Tier::Kernel
        }
    }
}

/// A policy file with one entry per game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyFile {
    /// Games.
    #[serde(default, rename = "game")]
    pub games: Vec<GamePolicy>,
}

impl PolicyFile {
    /// Parses and validates a TOML policy file.
    pub fn from_toml(s: &str) -> Result<PolicyFile, PolicyError> {
        let f: PolicyFile = toml::from_str(s).map_err(|e| PolicyError(format!("policy: {e}")))?;
        for (i, g) in f.games.iter().enumerate() {
            g.validate()?;
            if f.games[..i].iter().any(|o| o.id == g.id) {
                return Err(PolicyError(format!("game {} is listed twice", g.id)));
            }
        }
        Ok(f)
    }

    /// Looks a game up by id.
    pub fn game(&self, id: &str) -> Option<&GamePolicy> {
        self.games.iter().find(|g| g.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_example() {
        let f = PolicyFile::from_toml(
            r#"
            [[game]]
            id = "arena"
            name = "Arena"
            kernel = "required"

            [[game]]
            id = "casual"
            name = "Casual"
            minimum_tier = 1
            kernel = "optional"
            kernel_bonus = true
            "#,
        )
        .unwrap();
        assert_eq!(f.game("arena").unwrap().minimum_tier, Tier::ClientUser);
        assert_eq!(f.game("arena").unwrap().kernel, KernelMode::Required);
        assert_eq!(f.game("casual").unwrap().minimum_tier, Tier::Server);
        assert_eq!(f.game("casual").unwrap().highest_tier(), Tier::Kernel);
        assert!(f.game("nope").is_none());
    }

    #[test]
    fn defaults_are_tier_two_without_kernel() {
        let f = PolicyFile::from_toml("[[game]]\nid = \"a\"\nname = \"A\"\n").unwrap();
        let g = &f.games[0];
        assert_eq!(g, &GamePolicy::new("a", "A"));
        assert_eq!(g.highest_tier(), Tier::ClientUser);
    }

    #[test]
    fn rejects_bad_policies() {
        for bad in [
            "[[game]]\nid = \"a b\"\nname = \"A\"\n",
            "[[game]]\nid = \"a\"\nname = \" \"\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\nminimum_tier = 3\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\nminimum_tier = 4\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\nkernel_bonus = true\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\nkernel = \"always\"\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\n[[game]]\nid = \"a\"\nname = \"B\"\n",
            "[[game]]\nid = \"a\"\nname = \"A\"\nunknown = 1\n",
        ] {
            assert!(PolicyFile::from_toml(bad).is_err(), "{bad}");
        }
    }
}

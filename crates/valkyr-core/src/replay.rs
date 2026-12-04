//! Deterministic evidence recording. A recording holds the configuration,
//! the level geometry, the aim model and every event in order; replaying it
//! on any machine yields the same verdicts, which makes evidence auditable.

use crate::config::Config;
use crate::engine::Engine;
use crate::event::{Event, World};
use crate::flag::Verdict;
use crate::model::LogisticModel;
use crate::seq::SeqModel;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A recorded session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    /// Format id, `valkyr-replay-v1`.
    pub format: String,
    /// Engine configuration.
    pub config: Config,
    /// Level geometry.
    pub world: World,
    /// Aim model used.
    pub aim_model: LogisticModel,
    /// Every event, in ingest order.
    pub events: Vec<Event>,
    /// Sequence aim model used (`None`: window scoring was off).
    #[serde(default)]
    pub seq_model: Option<SeqModel>,
}

impl Recording {
    /// Empty recording.
    pub fn new(config: Config, world: World, aim_model: LogisticModel) -> Self {
        Recording {
            format: "valkyr-replay-v1".into(),
            config,
            world,
            aim_model,
            events: Vec::new(),
            seq_model: None,
        }
    }

    /// Re-runs the recording on a fresh engine (custom rules are not part of
    /// a recording).
    pub fn replay(&self) -> Vec<Verdict> {
        let mut e = Engine::new(self.config.clone());
        e.set_world(self.world.clone());
        e.set_aim_model(self.aim_model.clone());
        e.set_seq_model(self.seq_model.clone());
        e.ingest_all(self.events.iter())
    }

    /// Serializes to JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("recording serializes")
    }

    /// Parses JSON.
    pub fn from_json(s: &str) -> Result<Recording, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// SHA-256 of the JSON form, hex encoded, for tamper evident storage.
    pub fn digest(&self) -> String {
        let h = Sha256::digest(self.to_json().as_bytes());
        h.iter().map(|b| format!("{:02x}", b)).collect()
    }
}

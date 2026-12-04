//! Telemetry events the game server feeds into the engine.
//!
//! Every event carries `server_time_ms`, the time on the game server clock
//! when the server processed it. The engine never reads a clock itself, which
//! keeps detection deterministic and replayable.

use crate::math::{Aabb, Vec3};
use serde::{Deserialize, Serialize};

/// Account or player identifier chosen by the game.
pub type PlayerId = u64;

/// One telemetry event. JSON form: an object with a `"type"` field in snake
/// case, for example `{"type":"frame","player":7,...}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A player input or state update for one tick.
    Frame(Frame),
    /// A shot or melee swing.
    Shot(Shot),
    /// A cooldown limited ability.
    Ability(AbilityUse),
    /// A change of a numeric resource (currency, ammo, score).
    Economy(EconomyChange),
    /// Creation, transfer or destruction of a unique item.
    Item(ItemEvent),
    /// A sound a player made that others can hear.
    Sound(SoundEvent),
    /// A spawn, respawn or server authorized teleport.
    Spawn(Spawn),
    /// Player metadata the game chooses to share (skill rating, team).
    Profile(Profile),
    /// A decoy entity (honeypot) placed or removed by the server.
    Decoy(Decoy),
    /// Marks the end of a match. Finalizes per match features.
    MatchEnd(MatchEnd),
    /// Result of verifying a client heartbeat (see valkyr-client).
    Client(ClientReport),
    /// A client claim about game state next to the server truth (health,
    /// ammo, speed, cooldowns, currency). See [`crate::state`].
    State(StateReport),
}

impl Event {
    /// Server time of the event in milliseconds.
    pub fn server_time_ms(&self) -> u64 {
        match self {
            Event::Frame(e) => e.server_time_ms,
            Event::Shot(e) => e.server_time_ms,
            Event::Ability(e) => e.server_time_ms,
            Event::Economy(e) => e.server_time_ms,
            Event::Item(e) => e.server_time_ms,
            Event::Sound(e) => e.server_time_ms,
            Event::Spawn(e) => e.server_time_ms,
            Event::Profile(e) => e.server_time_ms,
            Event::Decoy(e) => e.server_time_ms,
            Event::MatchEnd(e) => e.server_time_ms,
            Event::Client(e) => e.server_time_ms,
            Event::State(e) => e.server_time_ms,
        }
    }

    /// The player the event is about, if any.
    pub fn player(&self) -> Option<PlayerId> {
        match self {
            Event::Frame(e) => Some(e.player),
            Event::Shot(e) => Some(e.player),
            Event::Ability(e) => Some(e.player),
            Event::Economy(e) => Some(e.player),
            Event::Item(e) => e.to.or(e.from),
            Event::Sound(e) => Some(e.player),
            Event::Spawn(e) => Some(e.player),
            Event::Profile(e) => Some(e.player),
            Event::Client(e) => Some(e.player),
            Event::State(e) => Some(e.player),
            Event::Decoy(_) | Event::MatchEnd(_) => None,
        }
    }
}

/// Per tick state of one player as received by the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// Player.
    pub player: PlayerId,
    /// Client input sequence number, strictly increasing per player.
    pub seq: u64,
    /// Client clock in milliseconds, as reported by the client.
    pub client_time_ms: u64,
    /// Server clock in milliseconds when the input was processed.
    pub server_time_ms: u64,
    /// Feet position.
    pub position: Vec3,
    /// View yaw in degrees.
    pub yaw: f64,
    /// View pitch in degrees.
    pub pitch: f64,
    /// Whether the client claims to stand on the ground.
    #[serde(default)]
    pub on_ground: bool,
    /// Whether the jump button was pressed this tick.
    #[serde(default)]
    pub jump: bool,
}

/// Body part hit by a shot, as reported by the game's own hit detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bone {
    /// Head.
    Head,
    /// Torso.
    Body,
    /// Arms and legs.
    Limb,
}

/// A shot fired by a player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Shooter.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Client clock in milliseconds.
    pub client_time_ms: u64,
    /// Weapon id, matched against `CombatConfig::weapons`.
    #[serde(default)]
    pub weapon: u32,
    /// Yaw of the shot direction in degrees.
    pub yaw: f64,
    /// Pitch of the shot direction in degrees.
    pub pitch: f64,
    /// Player the client claims to have hit.
    #[serde(default)]
    pub target: Option<PlayerId>,
    /// Body part the client claims to have hit.
    #[serde(default)]
    pub bone: Option<Bone>,
    /// One way latency of the shooter measured by the server, in ms.
    #[serde(default)]
    pub latency_ms: u32,
}

/// Use of an ability with a cooldown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbilityUse {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Ability id, matched against `CombatConfig::abilities`.
    pub ability: u32,
}

/// A change to a numeric resource that the server applied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EconomyChange {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Resource name, matched against `EconomyConfig::resources`.
    pub resource: String,
    /// Change applied.
    pub delta: f64,
    /// Balance after the change, as stored by the game.
    pub balance: f64,
    /// Free form reason, kept in evidence.
    #[serde(default)]
    pub reason: String,
}

/// What happened to a unique item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemAction {
    /// The item came into existence (drop, craft, purchase).
    Create,
    /// The item moved from one owner to another.
    Transfer,
    /// The item was consumed or deleted.
    Destroy,
}

/// Life cycle event of a unique item, used for duplication detection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemEvent {
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Unique item id assigned by the game.
    pub item: u64,
    /// What happened.
    pub action: ItemAction,
    /// Previous owner.
    #[serde(default)]
    pub from: Option<PlayerId>,
    /// New owner.
    #[serde(default)]
    pub to: Option<PlayerId>,
}

/// A sound made by a player (footsteps, shots, reloads).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundEvent {
    /// Player that made the sound.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Where the sound originated.
    pub position: Vec3,
    /// Radius in meters within which other players can hear it.
    pub radius: f64,
}

/// A spawn or server authorized teleport. Resets movement history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spawn {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// New feet position.
    pub position: Vec3,
    /// Team id. Players on the same team are not enemies.
    #[serde(default)]
    pub team: u32,
}

/// Optional metadata about a player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Skill rating used to pick the population bracket.
    #[serde(default)]
    pub rating: Option<f64>,
    /// Smallest yaw step the player's mouse settings can produce, in degrees.
    #[serde(default)]
    pub mouse_step_deg: Option<f64>,
    /// Matches played on this account.
    #[serde(default)]
    pub matches_played: Option<u32>,
}

/// A honeypot entity. The server sends it in a form an honest client never
/// renders (dormant, culled, or behind the world), so reacting to it means the
/// client is reading raw network state or memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decoy {
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Decoy id, unique among decoys.
    pub id: u64,
    /// Feet position. `None` removes the decoy.
    #[serde(default)]
    pub position: Option<Vec3>,
    /// Players the decoy was sent to. Empty means every player.
    #[serde(default)]
    pub shown_to: Vec<PlayerId>,
}

/// End of a match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchEnd {
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
}

/// Outcome of a client heartbeat check, forwarded by the game server.
/// Client signals are hints: they raise suspicion slightly, never decide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClientReport {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// Protocol problems (bad signature, replayed counter, wrong build).
    #[serde(default)]
    pub problems: Vec<String>,
    /// Raised tamper signals (debugger, unexpected modules, overlays).
    #[serde(default)]
    pub signals: Vec<String>,
}

/// A value the client claims next to the value the server holds, for the
/// server truth state checks in [`crate::state`]. Either value may be
/// missing: a claim alone is still checked against the bounds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateReport {
    /// Player.
    pub player: PlayerId,
    /// Server clock in milliseconds.
    pub server_time_ms: u64,
    /// State key, for example `health`, `ammo.rifle`, `speed`,
    /// `cooldown.dash` or `currency.gold`.
    pub key: String,
    /// Value the client claims (from its own packets or a state echo).
    #[serde(default)]
    pub client_value: Option<f64>,
    /// Value the server holds.
    #[serde(default)]
    pub server_value: Option<f64>,
    /// Lowest legal value, overriding the configured rule.
    #[serde(default)]
    pub min: Option<f64>,
    /// Highest legal value, overriding the configured rule.
    #[serde(default)]
    pub max: Option<f64>,
}

/// Static level geometry declared by the game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct World {
    /// Solid boxes. Players cannot pass through them and they block sight.
    #[serde(default)]
    pub colliders: Vec<Aabb>,
    /// Boxes that block sight but not movement (foliage, smoke volumes).
    #[serde(default)]
    pub occluders: Vec<Aabb>,
    /// Height of an infinite ground plane, if the level has one.
    #[serde(default)]
    pub floor_y: Option<f64>,
}

impl World {
    /// True when nothing blocks the segment between two points.
    pub fn line_of_sight(&self, a: crate::math::Vec3, b: crate::math::Vec3) -> bool {
        !self
            .colliders
            .iter()
            .chain(self.occluders.iter())
            .any(|c| c.segment_hit(a, b).is_some())
    }

    /// True when geometry is declared at all.
    pub fn has_geometry(&self) -> bool {
        !self.colliders.is_empty() || self.floor_y.is_some()
    }
}

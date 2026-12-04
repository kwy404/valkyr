//! Player archetypes (honest skill levels and connections) and cheat kinds.

use crate::rng::Rng;

/// Honest player archetypes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Archetype {
    /// Casual player: slow reactions, loose aim, little crosshair placement.
    Casual,
    /// Average player.
    Average,
    /// Skilled player.
    Skilled,
    /// Pro: fast reactions, precise aim, strong crosshair placement.
    Pro,
    /// Average player on a bad connection (latency, loss, spikes).
    BadConnection,
    /// Skilled player who bunny hops with the scroll wheel.
    ScrollHopper,
    /// Average player on a young account (only in the smurf series).
    NewAccount,
}

impl Archetype {
    /// Archetypes cycled through in mixed matches.
    pub const CYCLE: [Archetype; 6] = [
        Archetype::Casual,
        Archetype::Average,
        Archetype::Skilled,
        Archetype::Pro,
        Archetype::BadConnection,
        Archetype::ScrollHopper,
    ];

    /// Stable name.
    pub fn name(self) -> &'static str {
        match self {
            Archetype::Casual => "casual",
            Archetype::Average => "average",
            Archetype::Skilled => "skilled",
            Archetype::Pro => "pro",
            Archetype::BadConnection => "bad_connection",
            Archetype::ScrollHopper => "scroll_hopper",
            Archetype::NewAccount => "new_account",
        }
    }

    /// Underlying aim skill level, 0 casual to 3 pro.
    pub fn level(self) -> usize {
        match self {
            Archetype::Casual => 0,
            Archetype::Average | Archetype::BadConnection | Archetype::NewAccount => 1,
            Archetype::Skilled | Archetype::ScrollHopper => 2,
            Archetype::Pro => 3,
        }
    }
}

/// Cheat kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cheat {
    /// Snaps onto heads in one frame and fires at once.
    BlatantAimbot,
    /// Smoothed aimbot with human like reaction delays and fake overshoot.
    HumanizedAimbot,
    /// Only corrects the last few degrees of a human aim movement.
    LowFovAssist,
    /// Fires the moment the crosshair is over an enemy.
    Triggerbot,
    /// Sees through walls: tracks, pre aims and paths toward hidden enemies.
    Wallhack,
    /// Subtle wallhack: only sometimes pre aims a hidden enemy or tracks it
    /// through a wall, and rarely paths toward it.
    ClosetWallhack,
    /// Radar: paths toward hidden enemies, aims like an honest player.
    Radar,
    /// ESP that also draws server decoys and glances at them.
    EspDecoy,
    /// Client clock and movement scaled 1.2 to 1.5.
    Speedhack,
    /// Hovers in the air.
    Fly,
    /// Jumps across the map.
    Teleport,
    /// Frame perfect scripted bunny hops.
    BhopScript,
    /// Holds packets while engaging and releases them in bursts.
    FakeLag,
    /// Re-sends old input packets.
    Replay,
    /// Fires faster than the weapon allows.
    FireRate,
    /// Duplicates items through an exploit.
    Dupe,
    /// Strong player on a fresh account (series scenario).
    Smurf,
}

impl Cheat {
    /// Cheats mixed into regular matches (smurf has its own scenario).
    pub const MATCH: [Cheat; 16] = [
        Cheat::BlatantAimbot,
        Cheat::HumanizedAimbot,
        Cheat::LowFovAssist,
        Cheat::Triggerbot,
        Cheat::Wallhack,
        Cheat::Radar,
        Cheat::EspDecoy,
        Cheat::ClosetWallhack,
        Cheat::Speedhack,
        Cheat::Fly,
        Cheat::Teleport,
        Cheat::BhopScript,
        Cheat::FakeLag,
        Cheat::Replay,
        Cheat::FireRate,
        Cheat::Dupe,
    ];

    /// Stable name.
    pub fn name(self) -> &'static str {
        match self {
            Cheat::BlatantAimbot => "blatant_aimbot",
            Cheat::HumanizedAimbot => "humanized_aimbot",
            Cheat::LowFovAssist => "low_fov_assist",
            Cheat::Triggerbot => "triggerbot",
            Cheat::Wallhack => "wallhack",
            Cheat::ClosetWallhack => "closet_wallhack",
            Cheat::Radar => "radar",
            Cheat::EspDecoy => "esp_decoy",
            Cheat::Speedhack => "speedhack",
            Cheat::Fly => "fly",
            Cheat::Teleport => "teleport",
            Cheat::BhopScript => "bhop_script",
            Cheat::FakeLag => "fake_lag",
            Cheat::Replay => "replay",
            Cheat::FireRate => "fire_rate",
            Cheat::Dupe => "dupe",
            Cheat::Smurf => "smurf",
        }
    }

    /// Cheats that change aiming.
    pub fn is_aim(self) -> bool {
        matches!(
            self,
            Cheat::BlatantAimbot | Cheat::HumanizedAimbot | Cheat::LowFovAssist | Cheat::Triggerbot
        )
    }

    /// Cheats that give information.
    pub fn is_info(self) -> bool {
        matches!(
            self,
            Cheat::Wallhack | Cheat::ClosetWallhack | Cheat::Radar | Cheat::EspDecoy
        )
    }

    /// Cheats that break movement physics.
    pub fn is_movement(self) -> bool {
        matches!(
            self,
            Cheat::Speedhack | Cheat::Fly | Cheat::Teleport | Cheat::BhopScript
        )
    }

    /// Cheats that abuse the network layer.
    pub fn is_network(self) -> bool {
        matches!(self, Cheat::Speedhack | Cheat::FakeLag | Cheat::Replay)
    }
}

/// What a simulated player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Honest player.
    Honest(Archetype),
    /// Cheater with an underlying honest skill.
    Cheater(Cheat, Archetype),
}

impl Role {
    /// Display name, for example `honest:pro` or `wallhack`.
    pub fn label(self) -> String {
        match self {
            Role::Honest(a) => format!("honest:{}", a.name()),
            Role::Cheater(c, _) => c.name().to_string(),
        }
    }
    /// Base archetype.
    pub fn archetype(self) -> Archetype {
        match self {
            Role::Honest(a) | Role::Cheater(_, a) => a,
        }
    }
    /// Cheat, if any.
    pub fn cheat(self) -> Option<Cheat> {
        match self {
            Role::Honest(_) => None,
            Role::Cheater(c, _) => Some(c),
        }
    }
}

/// Human skill parameters drawn per player from the archetype.
#[derive(Clone, Debug)]
pub struct Skill {
    /// Median visual reaction time, ms.
    pub reaction_ms: f64,
    /// Log sd of reaction time.
    pub reaction_sigma: f64,
    /// Fitts intercept, ms.
    pub fitts_a: f64,
    /// Fitts slope, ms per bit.
    pub fitts_b: f64,
    /// Endpoint error sd as a fraction of amplitude.
    pub endpoint_sd: f64,
    /// Mean overshoot as a fraction of amplitude.
    pub overshoot_bias: f64,
    /// Tremor sd in degrees per tick.
    pub tremor_deg: f64,
    /// Median delay from settling on target to firing, ms.
    pub trigger_ms: f64,
    /// Share of acquisitions fired as flick shots.
    pub flick_share: f64,
    /// Chance to pre aim a common angle while moving.
    pub crosshair_placement: f64,
    /// Aim at head height instead of the chest.
    pub head_aim: f64,
    /// Recoil control, 0 none to 1 perfect.
    pub recoil_control: f64,
    /// Mouse yaw step in degrees.
    pub mouse_step: f64,
    /// Skill rating.
    pub rating: f64,
    /// Running speed in m/s.
    pub run_speed: f64,
    /// Smooth pursuit gain while tracking.
    pub pursuit_gain: f64,
}

impl Skill {
    /// Draws a skill for a level (0 casual .. 3 pro).
    pub fn draw(level: usize, rng: &mut Rng) -> Skill {
        let l = level.min(3);
        let pick = |v: [f64; 4]| v[l];
        let j = |rng: &mut Rng, x: f64, rel: f64| x * (1.0 + rel * rng.normal()).max(0.3);
        Skill {
            reaction_ms: j(rng, pick([300.0, 255.0, 215.0, 172.0]), 0.07),
            reaction_sigma: pick([0.25, 0.22, 0.2, 0.18]),
            fitts_a: j(rng, pick([150.0, 120.0, 100.0, 85.0]), 0.1),
            fitts_b: j(rng, pick([135.0, 115.0, 98.0, 82.0]), 0.1),
            endpoint_sd: j(rng, pick([0.13, 0.11, 0.085, 0.065]), 0.1),
            overshoot_bias: j(rng, pick([0.06, 0.05, 0.04, 0.03]), 0.3),
            tremor_deg: j(rng, pick([0.10, 0.08, 0.06, 0.045]), 0.15),
            trigger_ms: j(rng, pick([230.0, 185.0, 145.0, 115.0]), 0.1),
            flick_share: pick([0.03, 0.08, 0.15, 0.25]),
            crosshair_placement: pick([0.1, 0.3, 0.55, 0.8]),
            head_aim: pick([0.2, 0.45, 0.7, 0.9]),
            recoil_control: pick([0.2, 0.4, 0.6, 0.8]),
            mouse_step: 0.022 * j(rng, pick([2.6, 2.0, 1.6, 1.2]), 0.2),
            rating: pick([600.0, 1000.0, 1500.0, 2000.0]) + rng.range(5.0, 245.0),
            run_speed: rng.range(6.3, 6.95),
            pursuit_gain: pick([0.7, 0.8, 0.88, 0.94]),
        }
    }
}

/// Connection quality.
#[derive(Clone, Debug)]
pub struct NetProfile {
    /// One way base latency, ms.
    pub latency_ms: f64,
    /// Mean extra jitter delay, ms.
    pub jitter_ms: f64,
    /// Frame loss probability.
    pub loss: f64,
    /// Mean seconds between lag spikes (0 = none).
    pub spike_every_s: f64,
    /// Spike length range, ms.
    pub spike_ms: (f64, f64),
}

impl NetProfile {
    /// Typical home connection.
    pub fn good(rng: &mut Rng) -> NetProfile {
        NetProfile {
            latency_ms: rng.range(10.0, 45.0),
            jitter_ms: rng.range(1.0, 5.0),
            loss: rng.range(0.0, 0.004),
            spike_every_s: if rng.chance(0.3) {
                rng.range(60.0, 180.0)
            } else {
                0.0
            },
            spike_ms: (250.0, 450.0),
        }
    }
    /// Bad connection: high latency, jitter, loss and lag spikes.
    pub fn bad(rng: &mut Rng) -> NetProfile {
        NetProfile {
            latency_ms: rng.range(80.0, 150.0),
            jitter_ms: rng.range(8.0, 30.0),
            loss: rng.range(0.02, 0.06),
            spike_every_s: rng.range(12.0, 35.0),
            spike_ms: (250.0, 900.0),
        }
    }
}

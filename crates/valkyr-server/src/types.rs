//! Request, response and webhook payload types of the HTTP API.
//!
//! Engine types ([`valkyr_core::Event`], [`valkyr_core::Verdict`],
//! [`valkyr_core::TrustReport`], ...) are used as they are; this module only
//! declares the wrappers around them.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use valkyr_client::{Challenge, Heartbeat, HeartbeatReport, Hello};
use valkyr_core::review::{CaseOutcome, CollusionPair};
use valkyr_core::{
    Action, Event, EvidenceBundle, Flag, MatchReport, PlayerId, TrustReport, Verdict,
};

/// Error body: `{"error":{"code":"...","message":"..."}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// The error.
    pub error: ErrorDetail,
}

/// Error code and message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorDetail {
    /// Stable snake case code.
    pub code: String,
    /// Human readable explanation.
    pub message: String,
}

/// `POST /v1/matches/{match_id}/events` body (also the
/// `telemetry-batch.schema.json` document).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventBatch {
    /// Events in order.
    pub events: Vec<Event>,
}

/// `POST /v1/matches/{match_id}/events` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventsResponse {
    /// Number of events processed.
    pub accepted: usize,
    /// Verdicts produced by the batch.
    pub verdicts: Vec<Verdict>,
}

/// `POST /v1/matches/{match_id}/end` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EndResponse {
    /// Per player match reports.
    pub reports: Vec<MatchReport>,
    /// Verdicts produced by the end of match analysis.
    pub verdicts: Vec<Verdict>,
}

/// One enforcement decision (polling queue entry and `action` webhook data).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionItem {
    /// Increasing id, used as the polling cursor.
    pub id: u64,
    /// Player.
    pub player: PlayerId,
    /// Decided action.
    pub action: Action,
    /// Why, as explained by the trust policy.
    pub reason: String,
    /// Match the triggering evidence came from (`null` for client sessions).
    pub match_id: Option<String>,
    /// Server wall clock, Unix milliseconds.
    pub at_ms: u64,
}

/// `GET /v1/actions` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionsResponse {
    /// Actions with `id > since`, oldest first.
    pub actions: Vec<ActionItem>,
    /// Pass as `since` on the next poll.
    pub cursor: u64,
}

/// `GET /v1/players/{player}/verdicts` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VerdictsResponse {
    /// Newest first.
    pub verdicts: Vec<Verdict>,
}

/// `POST /v1/sessions` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRequest {
    /// Player the client belongs to.
    pub player: PlayerId,
    /// The client hello.
    pub hello: Hello,
}

/// `POST /v1/sessions` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionResponse {
    /// Session id (also inside the challenge).
    pub session_id: String,
    /// First challenge.
    pub challenge: Challenge,
}

/// `POST /v1/sessions/{session_id}/heartbeat` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeartbeatRequest {
    /// Signed heartbeat.
    pub heartbeat: Heartbeat,
}

/// `POST /v1/sessions/{session_id}/heartbeat` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatResponse {
    /// Verification result.
    pub report: HeartbeatReport,
    /// Next challenge.
    pub challenge: Challenge,
}

/// `POST /v1/review/jurors` body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JurorRequest {
    /// Juror account id.
    pub id: u64,
    /// Trust weight in 0..1.
    pub weight: f64,
}

/// `POST /v1/review/cases` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseRequest {
    /// Suspect.
    pub player: PlayerId,
    /// Known answer for calibration cases (`true` = cheating).
    #[serde(default)]
    pub gold: Option<bool>,
    /// Jurors that must not sit on this case (friends, same match).
    #[serde(default)]
    pub exclusions: Vec<u64>,
}

/// `POST /v1/review/cases` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseCreated {
    /// New case id.
    pub case_id: u64,
    /// Jurors drawn for the case.
    pub assigned: Vec<u64>,
}

/// Status of a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseStatus {
    /// Votes are being collected.
    Open,
    /// An outcome exists.
    Closed,
}

/// Case summary in `GET /v1/review/cases`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseSummary {
    /// Case id.
    pub id: u64,
    /// Suspect.
    pub suspect: PlayerId,
    /// Open time, Unix milliseconds.
    pub opened_ms: u64,
    /// Status.
    pub status: CaseStatus,
    /// Whether the juror in the query already voted (absent without one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voted: Option<bool>,
}

/// `GET /v1/review/cases` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseList {
    /// Cases, newest first.
    pub cases: Vec<CaseSummary>,
}

/// Case view without votes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseView {
    /// Case id.
    pub id: u64,
    /// Suspect.
    pub suspect: PlayerId,
    /// Open time, Unix milliseconds.
    pub opened_ms: u64,
    /// Status.
    pub status: CaseStatus,
    /// Outcome once closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<CaseOutcome>,
}

/// `GET /v1/review/cases/{id}` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseDetail {
    /// The case (votes stay hidden while it is open).
    pub case: CaseView,
    /// Evidence bundle snapshot taken when the case was opened.
    pub evidence: EvidenceBundle,
}

/// A vote choice in the API (lowercase on the wire).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoteChoice {
    /// The evidence shows cheating.
    Cheating,
    /// The evidence shows legitimate play.
    Clean,
    /// Cannot tell.
    Unsure,
}

impl From<VoteChoice> for valkyr_core::review::Choice {
    fn from(c: VoteChoice) -> Self {
        match c {
            VoteChoice::Cheating => valkyr_core::review::Choice::Cheating,
            VoteChoice::Clean => valkyr_core::review::Choice::Clean,
            VoteChoice::Unsure => valkyr_core::review::Choice::Unsure,
        }
    }
}

/// `POST /v1/review/cases/{id}/votes` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoteRequest {
    /// Juror id; optional for keys bound to a juror.
    #[serde(default)]
    pub juror: Option<u64>,
    /// The vote.
    pub choice: VoteChoice,
}

/// `GET /v1/review/collusion` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollusionResponse {
    /// Suspicious juror pairs.
    pub pairs: Vec<CollusionPair>,
}

/// `GET /v1/health` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// Always `ok` when the service answers.
    pub status: String,
    /// Service version.
    pub version: String,
    /// Live matches.
    pub matches: usize,
    /// Players in the trust ledger.
    pub players: usize,
}

/// One audit log entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Server wall clock, Unix milliseconds.
    pub at_ms: u64,
    /// Key name, or `system`.
    pub actor: String,
    /// What happened, for example `player.clear`.
    pub action: String,
    /// What it happened to, for example `player:7`.
    pub target: String,
    /// Free text detail.
    pub detail: String,
}

/// `GET /v1/audit` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditResponse {
    /// Newest first.
    pub entries: Vec<AuditEntry>,
}

/// Webhook envelope: `{"id","type","created_ms","data"}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebhookEnvelope<T> {
    /// Event id, `evt_` followed by 32 hex digits. Stable across retries.
    pub id: String,
    /// Event type, for example `verdict` or `ban.created`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Creation time, Unix milliseconds.
    pub created_ms: u64,
    /// Type specific data.
    pub data: T,
}

/// Data of a `verdict` webhook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerdictData {
    /// Match the evidence came from (`null` for client sessions).
    pub match_id: Option<String>,
    /// The verdict.
    pub verdict: Verdict,
}

/// Data of a `review.closed` webhook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewClosedData {
    /// Case id.
    pub case_id: u64,
    /// Suspect.
    pub suspect: PlayerId,
    /// Jury outcome.
    pub outcome: CaseOutcome,
}

// ------------------------------------------------------------------ moderation

/// Kind of ban.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BanKind {
    /// Matchmaking only with other suspects; the player is not told.
    Shadow,
    /// Ends at `expires_ms`.
    Temporary,
    /// No end. Never created automatically unless `bans.auto = "permanent"`.
    Permanent,
}

/// Life cycle of a ban.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BanStatus {
    /// Waiting for a ban wave; not visible to game servers.
    Queued,
    /// In effect.
    Active,
    /// A temporary ban that ran out.
    Expired,
    /// Lifted (unban or overturned appeal).
    Revoked,
}

/// Who created a ban.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BanSource {
    /// A moderator or operator through the API.
    Manual,
    /// The trust policy (capped by `bans.auto`).
    Policy,
}

/// Evidence stored with a ban when it is created.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BanEvidence {
    /// Recent flags of the player.
    pub flags: Vec<Flag>,
    /// Recent valkyr-guard signals of the player.
    pub signals: Vec<GuardSignalRecord>,
    /// Replay ids supplied with the ban.
    pub replay_ids: Vec<String>,
    /// Model scores supplied with the ban plus the trust probability.
    pub model_scores: BTreeMap<String, f64>,
    /// Trust report snapshot.
    pub trust: TrustReport,
}

/// A ban.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ban {
    /// Ban id.
    pub id: u64,
    /// Player.
    pub player: PlayerId,
    /// Kind.
    pub kind: BanKind,
    /// `global`, `game:<id>`, `server:<id>` or `league:<id>`.
    pub scope: String,
    /// Why.
    pub reason: String,
    /// Status.
    pub status: BanStatus,
    /// Who created it.
    pub source: BanSource,
    /// Key name of the creator, or `policy`.
    pub created_by: String,
    /// Creation time, Unix milliseconds.
    pub created_ms: u64,
    /// When a queued ban takes effect.
    #[serde(default)]
    pub activates_ms: Option<u64>,
    /// When it took effect.
    #[serde(default)]
    pub started_ms: Option<u64>,
    /// Length of a temporary ban in seconds, counted from `started_ms`.
    #[serde(default)]
    pub duration_secs: Option<u64>,
    /// End of a temporary ban.
    #[serde(default)]
    pub expires_ms: Option<u64>,
    /// Wave that activated it.
    #[serde(default)]
    pub wave_id: Option<u64>,
    /// When it expired or was revoked.
    #[serde(default)]
    pub ended_ms: Option<u64>,
    /// Why it was revoked.
    #[serde(default)]
    pub end_reason: Option<String>,
    /// Match the triggering evidence came from.
    #[serde(default)]
    pub match_id: Option<String>,
    /// Evidence bundle (only in `GET /v1/bans/{ban_id}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<BanEvidence>,
}

impl Ban {
    /// The ban without its evidence (lists, webhooks, stream).
    pub fn summary(&self) -> Ban {
        Ban {
            evidence: None,
            ..self.clone()
        }
    }
}

fn global_scope() -> String {
    "global".into()
}

/// `POST /v1/bans` body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BanRequest {
    /// Player.
    pub player: PlayerId,
    /// Kind.
    pub kind: BanKind,
    /// Scope, default `global`.
    #[serde(default = "global_scope")]
    pub scope: String,
    /// Why (shown to reviewers and in appeals).
    pub reason: String,
    /// Required for temporary bans.
    #[serde(default)]
    pub duration_secs: Option<u64>,
    /// Queue for the next ban wave instead of taking effect now.
    #[serde(default)]
    pub wave: bool,
    /// Replay ids to keep with the evidence.
    #[serde(default)]
    pub replay_ids: Vec<String>,
    /// Model scores to keep with the evidence.
    #[serde(default)]
    pub model_scores: BTreeMap<String, f64>,
    /// Match the decision is about.
    #[serde(default)]
    pub match_id: Option<String>,
}

/// `GET /v1/bans` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BanList {
    /// Newest first, without evidence.
    pub bans: Vec<Ban>,
}

/// Who filed an appeal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppealFiler {
    /// The player (relayed by the game).
    Player,
    /// An operator on the player's behalf.
    Operator,
}

/// State of an appeal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppealStatus {
    /// Waiting for a reviewer.
    Open,
    /// The ban stays.
    Upheld,
    /// The ban was lifted and the evidence cleared.
    Overturned,
    /// The ban was shortened.
    Reduced,
}

/// A reviewer decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppealDecision {
    /// Keep the ban.
    Uphold,
    /// Lift the ban and clear the player's evidence.
    Overturn,
    /// Turn the ban into a shorter temporary ban.
    Reduce,
}

/// The decision taken on an appeal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppealOutcome {
    /// Decision.
    pub decision: AppealDecision,
    /// Reviewer note.
    pub note: String,
    /// Key name of the reviewer.
    pub reviewer: String,
    /// Decision time, Unix milliseconds.
    pub decided_ms: u64,
}

/// An appeal against a ban.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Appeal {
    /// Appeal id.
    pub id: u64,
    /// Ban appealed.
    pub ban_id: u64,
    /// Player.
    pub player: PlayerId,
    /// Who filed it.
    pub filed_by: AppealFiler,
    /// The player's statement.
    pub statement: String,
    /// Status.
    pub status: AppealStatus,
    /// Filing time, Unix milliseconds.
    pub filed_ms: u64,
    /// Review jury case opened for it (`bans.appeal_jury`).
    #[serde(default)]
    pub case_id: Option<u64>,
    /// Decision once taken.
    #[serde(default)]
    pub outcome: Option<AppealOutcome>,
}

/// `POST /v1/bans/{ban_id}/appeals` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppealRequest {
    /// Who files it.
    pub filed_by: AppealFiler,
    /// The player's statement.
    pub statement: String,
}

/// `POST /v1/appeals/{appeal_id}/decision` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRequest {
    /// Decision.
    pub decision: AppealDecision,
    /// Note kept in the audit log and sent to webhooks.
    #[serde(default)]
    pub note: String,
    /// For `reduce`: new length of the ban in seconds from its start.
    #[serde(default)]
    pub duration_secs: Option<u64>,
}

/// `GET /v1/appeals` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppealList {
    /// Newest first.
    pub appeals: Vec<Appeal>,
}

/// `POST /v1/warnings` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarningRequest {
    /// Player.
    pub player: PlayerId,
    /// Message for the player.
    pub reason: String,
    /// Scope, default `global`.
    #[serde(default = "global_scope")]
    pub scope: String,
    /// Match.
    #[serde(default)]
    pub match_id: Option<String>,
}

/// A warning (`warning` webhook data).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    /// Warning id.
    pub id: u64,
    /// Player.
    pub player: PlayerId,
    /// Message for the player.
    pub reason: String,
    /// Scope.
    pub scope: String,
    /// Match.
    #[serde(default)]
    pub match_id: Option<String>,
    /// Key name of the moderator.
    pub by: String,
    /// Time, Unix milliseconds.
    pub at_ms: u64,
}

/// `POST /v1/kicks` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KickRequest {
    /// Player.
    pub player: PlayerId,
    /// Why.
    pub reason: String,
    /// Match to remove the player from.
    #[serde(default)]
    pub match_id: Option<String>,
}

/// A kick (`kick` webhook data; also queued on `GET /v1/actions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kick {
    /// Kick id.
    pub id: u64,
    /// Player.
    pub player: PlayerId,
    /// Why.
    pub reason: String,
    /// Match.
    #[serde(default)]
    pub match_id: Option<String>,
    /// Key name of the moderator.
    pub by: String,
    /// Time, Unix milliseconds.
    pub at_ms: u64,
    /// Id of the matching entry on the action queue.
    pub action_id: u64,
}

/// What started a ban wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveTrigger {
    /// The configured schedule.
    Schedule,
    /// `POST /v1/waves/run`.
    Manual,
}

/// An executed ban wave (`wave.executed` webhook data).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wave {
    /// Wave id.
    pub id: u64,
    /// Execution time, Unix milliseconds.
    pub executed_ms: u64,
    /// What started it.
    pub trigger: WaveTrigger,
    /// Bans activated.
    pub bans: Vec<u64>,
}

/// `GET /v1/waves` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WavesResponse {
    /// `off`, `interval` or `delay`.
    pub mode: String,
    /// Next scheduled wave (interval mode) or earliest queued ban.
    pub next_wave_ms: Option<u64>,
    /// Queued bans, oldest first.
    pub queued: Vec<Ban>,
    /// Executed waves, newest first.
    pub history: Vec<Wave>,
}

/// `POST /v1/links` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkRequest {
    /// Player.
    pub player: PlayerId,
    /// Identifier kind, for example `device` or `payment`.
    pub kind: String,
    /// Identifier the game already tokenized or hashed. Never send raw
    /// hardware serials, card numbers or addresses.
    pub token: String,
}

/// One linked account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkView {
    /// The other account.
    pub account: PlayerId,
    /// Identifier kinds both accounts presented.
    pub shared_kinds: Vec<String>,
    /// Bans of the other account in effect now.
    pub bans_in_effect: Vec<u64>,
}

/// `GET /v1/players/{player}/links` and `POST /v1/links` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerLinks {
    /// Player.
    pub player: PlayerId,
    /// Linked accounts.
    pub links: Vec<LinkView>,
    /// Ban evasion risk in 0..1 (see `Evasion`).
    pub evasion_risk: f64,
}

/// A linked account with a ban in effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvasionLink {
    /// The banned account.
    pub account: PlayerId,
    /// Identifier kinds shared with it.
    pub shared_kinds: Vec<String>,
    /// Its ban.
    pub ban_id: u64,
    /// Kind of that ban.
    pub kind: BanKind,
    /// Scope of that ban.
    pub scope: String,
}

/// Ban evasion check of a player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evasion {
    /// `1 - 0.5^n` where n counts shared identifier kinds with banned
    /// accounts: 0 without links, 0.5 for one shared kind, 0.75 for two.
    /// A hint for review, never an automatic ban.
    pub risk: f64,
    /// Linked accounts with a ban in effect in the requested scopes.
    pub linked_banned: Vec<EvasionLink>,
}

/// `GET /v1/players/{player}/standing` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    /// Player.
    pub player: PlayerId,
    /// Scopes checked (empty: every scope).
    pub scopes: Vec<String>,
    /// False when a temporary or permanent ban is in effect.
    pub allowed: bool,
    /// A temporary or permanent ban is in effect.
    pub banned: bool,
    /// A shadow ban is in effect: match the player with other suspects.
    pub shadow: bool,
    /// Bans in effect (queued bans are never shown here).
    pub bans: Vec<Ban>,
    /// Warnings in the requested scopes.
    pub warnings: usize,
    /// Ban evasion check (empty unless `[links]` is enabled).
    pub evasion: Evasion,
}

// ------------------------------------------------------------------ guard

/// One typed signal inside a guard payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardSignal {
    /// Signal type, for example `injected_code` (see `docs/schemas/guard-signal.schema.json`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Occurrences since the previous envelope.
    #[serde(default = "one")]
    pub count: u32,
    /// Short technical detail without personal data (at most 200 characters are kept).
    #[serde(default)]
    pub detail: Option<String>,
    /// Agent clock of the observation, Unix milliseconds.
    #[serde(default)]
    pub observed_ms: Option<u64>,
}

fn one() -> u32 {
    1
}

/// The signed part of a guard envelope (the JSON text in `payload`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardPayload {
    /// Payload format version, 1.
    pub version: u32,
    /// Game id from the tier policy.
    #[serde(default)]
    pub game: Option<String>,
    /// valkyr-client session id the agent is bound to. When it names a live
    /// session on this server, the session's player is used.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Player id, when the agent knows it.
    #[serde(default)]
    pub player: Option<PlayerId>,
    /// Strictly increasing per key and session (replay protection).
    pub seq: u64,
    /// Agent wall clock when signed, Unix milliseconds.
    pub sent_ms: u64,
    /// Signals.
    pub signals: Vec<GuardSignal>,
}

/// `POST /v1/guard/signals` body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardEnvelope {
    /// Id of the pinned signing key (`[[guard.keys]]`).
    pub key_id: String,
    /// The `GuardPayload` as JSON text, exactly as signed.
    pub payload: String,
    /// Hex Ed25519 signature over `"valkyr-guard-signal-v1" || 0x00 || payload`.
    pub signature: String,
}

/// A guard signal as stored and forwarded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardSignalRecord {
    /// Server time of receipt, Unix milliseconds.
    pub at_ms: u64,
    /// Signing key id.
    pub key_id: String,
    /// Signal type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Trust ledger rule it maps to.
    pub rule: String,
    /// Occurrences.
    pub count: u32,
    /// Detail.
    #[serde(default)]
    pub detail: Option<String>,
}

/// `POST /v1/guard/signals` response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuardResponse {
    /// Player the signals were attributed to.
    pub player: PlayerId,
    /// Signals turned into flags.
    pub accepted: usize,
    /// Unknown signal types (ignored, for forward compatibility).
    pub ignored: Vec<String>,
    /// Verdicts produced.
    pub verdicts: Vec<Verdict>,
}

/// Data of a `guard.signal` webhook and stream event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardSignalData {
    /// Player.
    pub player: PlayerId,
    /// Session the agent is bound to.
    pub session_id: Option<String>,
    /// Envelope sequence number.
    pub seq: u64,
    /// Accepted signals.
    pub signals: Vec<GuardSignalRecord>,
    /// Resulting verdict, if any.
    pub verdict: Option<Verdict>,
}

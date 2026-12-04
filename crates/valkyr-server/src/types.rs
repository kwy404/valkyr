//! Request, response and webhook payload types of the HTTP API.
//!
//! Engine types ([`valkyr_core::Event`], [`valkyr_core::Verdict`],
//! [`valkyr_core::TrustReport`], ...) are used as they are; this module only
//! declares the wrappers around them.

use serde::{Deserialize, Serialize};
use valkyr_client::{Challenge, Heartbeat, HeartbeatReport, Hello};
use valkyr_core::review::{CaseOutcome, CollusionPair};
use valkyr_core::{Action, Event, EvidenceBundle, MatchReport, PlayerId, Verdict};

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
    /// `verdict`, `action` or `review.closed`.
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

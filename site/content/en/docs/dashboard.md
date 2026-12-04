---
title: Dashboard
description: valkyr-dashboard, the operator panel for live matches, trust, review, bans, rules, integrations and webhooks, built as one static page.
---

valkyr-dashboard is the operator panel for valkyr-server: a static page you host next to the server or open from disk. It talks to the HTTP API with a `read` key (and a `moderator` key for moderation), keeps nothing on its own servers and runs in English, Portuguese, Spanish and Japanese, in dark and light.

<div class="browser"><div class="browser-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><span class="browser-url">valkyr-dashboard / overview</span></div><div class="browser-view"><img class="only-dark" src="../assets/screens/overview-dark.webp" alt="valkyr-dashboard overview with players online, live matches, detections per minute and alerts" width="1200" height="1250" loading="lazy"><img class="only-light" src="../assets/screens/overview-light.webp" alt="valkyr-dashboard overview in the light theme" width="1200" height="1250" loading="lazy"></div></div>

## Screens

| Screen | What you do there |
|---|---|
| Overview | Players online, live matches, detections per minute, the trust distribution and the newest alerts. |
| Live matches | Every running match with its players and the latest flags. |
| Review queue | Cases with their evidence bundle, replay windows and jury votes. |
| Player profile | Trust over time, every verdict with its rule and numbers, linked accounts and standing. |
| Bans and appeals | Scoped bans, ban waves and appeals waiting for a decision. |
| Detections and rules | Every rule, its weight and how often it fired. |
| Protection tiers | Which tiers your game asks for and how many players run each. |
| Integrations | Connected game servers and bridges. |
| Webhooks and alerts | Signed webhooks per event type with delivery history. |
| API keys and team | Keys, roles and jurors. |

The screenshots on the home page show the dashboard with its built in demo data.

## Live updates

`GET /v1/stream` sends server sent events for new verdicts, actions, moderation records and guard signals, so the panel updates without polling. A slow client loses the oldest events and gets a `stream.dropped` event instead of slowing the server down.

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream

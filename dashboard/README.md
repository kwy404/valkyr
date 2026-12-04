# Valkyr dashboard

Operator console for [valkyr-server](https://github.com/kwy404/valkyr): live
matches, player trust, the review board, detector tuning, bans and appeals,
integrations, webhooks, team and settings. One static page, no backend of its
own, no build step at runtime.

![Overview](docs/screens/overview-dark.png)

## Try it

Open `dist/index.html#demo` from any static host (or straight from disk). The
demo runs on generated data in the browser: three fictional games, 520 players,
six live matches, cases, bans and appeals. Nothing is sent anywhere.

Without `#demo`, the login screen looks for a valkyr-server on the same origin
(or at the URL you type). If none answers it says so and shows the one line to
start one:

```sh
valkyr init && valkyr run
```

## Develop

Node 18 or newer, no dependencies.

```sh
npm run build    # src/ to dist/
npm run serve    # http://127.0.0.1:7431, --api http://127.0.0.1:7420 proxies /v1 and /metrics
npm run shots    # docs/screens/*.png with a local Chrome or Edge, headless
```

Useful URL parameters: `?demo=1`, `?theme=light|dark`, `?lang=en|pt|es|ja`,
`?still=1` (no motion), `?login=2fa` (preview the two factor screen).

## Screens

| Screen | What it does |
| --- | --- |
| Login | Server probe, API key, single sign on, two factor, demo entry |
| Overview | Players online, detections per minute, trust distribution, top signals, alerts, server health |
| Live matches | Top down map with positions and suspicion, roster, match feed |
| Player profile | Trust history, per signal explanation, aim model score and factors, replays with an aim trace viewer, linked accounts with reveal reasons, actions with audit trail |
| Review queue | Case cards, replay, evidence, verdict buttons, blind review, reviewer accuracy |
| Detections and rules | Per game mode switches and thresholds with live false positive estimates, aim model threshold, enforcement policy |
| Protection tiers | Server, client heartbeat and optional external kernel signal per game |
| Integrations | Game servers, plugins, setup wizard with code per plugin |
| Webhooks and alerts | Discord, Slack style and generic HTTP with HMAC signing, test send, delivery log, alert rules |
| Bans and appeals | Search, filters, bulk actions with typed confirmation, appeal decisions |
| API keys and team | Members and roles, keys, permission matrix with role preview, audit log |
| Settings | Retention, privacy, exports, player data requests |

Endpoints the server does not have yet are listed in [API-NEEDS.md](API-NEEDS.md).
Screens that need them say so inline in live mode.

## Stack

- [Monsoon](https://www.npmjs.com/package/monsooncss) 0.2.0 for the base layer,
  [Voodoo.js](https://www.npmjs.com/package/voodoojs) 1.1.0 for reactivity and
  templates, [glyphfox](https://www.npmjs.com/package/glyphfox) 1.3.1 icons.
  All pinned and vendored in `vendor/` (see `vendor/README.md`).
- Hand written SVG charts, map and replay viewer; custom select, slider, switch,
  checkbox, segmented control and tabs with WAI-ARIA keyboard support.
- Light and dark themes that opt out of forced dark modes, reduced motion
  support, English, Portuguese, Spanish and Japanese.

## License

MIT or Apache 2.0, same as Valkyr.

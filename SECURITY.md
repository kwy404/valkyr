# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub Security Advisories:

**https://github.com/kwy404/valkyr/security/advisories/new**

Do not open a public issue, pull request or discussion for a vulnerability. Include what you found, the affected component and version or commit, steps or a proof of concept to reproduce it, and the impact you expect. If you are not sure whether something is a vulnerability, report it privately anyway.

## Response targets

| Step | Target |
|---|---|
| Acknowledge the report | within 3 business days |
| First assessment (accepted, needs information, or out of scope) | within 7 days |
| Fix or mitigation for a confirmed issue | within 90 days, sooner for critical issues |
| Public advisory | when a fix is released, crediting you unless you prefer otherwise |

valkyr is maintained by one person, so these are targets, not guarantees. You will get status updates at least every two weeks while a report is open.

## Supported versions

| Version | Supported |
|---|---|
| `main` | yes |
| 0.1.x (once tagged) | yes |
| anything older | no |

Fixes land on `main` and in the newest release. There are no long term support branches yet.

## Scope

In scope:

- `valkyr-server` and the `valkyr` CLI: authentication, role checks, rate limits, request parsing, storage, webhook signing and delivery, the review page, the event stream, the audit log.
- `valkyr-core`: crashes, panics or unbounded resource use triggered by crafted events, and ways to make the engine flag an honest player that it should not (forged evidence through the API, not ordinary detector tuning).
- `valkyr-client` and `valkyr-sys`: memory safety issues, data sent beyond what [PRIVACY.md](PRIVACY.md) lists, flaws in the heartbeat protocol that let a third party (not the player on their own machine) forge or replay heartbeats.
- `valkyr-ffi`: memory safety at the C boundary when the documented ownership rules are followed.
- `valkyr-installer` and the release pipeline: signature or checksum bypasses, path traversal, privilege problems, tampered downloads.
- The website and generated documentation: script injection.

## Out of scope

- **Bypassing client tier signals.** The client SDK runs on a machine the player controls. Patching the collector, signing your own heartbeats with the session key, hiding a debugger, spoofing clock signals or editing protected values on your own machine is expected and documented in [THREAT-MODEL.md](THREAT-MODEL.md). Client signals are hints by design.
- **Evading detection with a cheat.** A cheat that avoids a detector is a detection gap, not a vulnerability. Detection gaps are welcome as ordinary issues with a reproducible simulation case, without a working cheat.
- Attacks that need the operator's API keys, webhook secrets, link salt, database or configuration file.
- Plain HTTP between components: the service has no TLS stack by design and must sit behind a TLS reverse proxy when it leaves the host.
- The separate valkyr-guard and valkyr-integrations projects (report those to their own repositories), third party game servers and platforms.
- Denial of service through sheer traffic volume, social engineering, and findings from automated scanners without a demonstrated impact.

## Safe harbor

We will not pursue or support legal action against you for security research that is done in good faith and follows this policy: you test only against your own installation or with explicit permission, you avoid harming players, operators, their data and their games, you do not access or keep data that is not yours beyond what is needed to show the issue, you give us reasonable time to fix the issue before disclosing it, and you do not develop or distribute cheats against games that use valkyr. If in doubt, ask first through a private advisory.

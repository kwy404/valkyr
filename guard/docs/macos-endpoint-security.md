# macOS sensor: Endpoint Security (design)

Status: design only. No code ships for this yet, because it cannot be
built or run without an entitlement that Apple grants per team (below).

## Why Endpoint Security

macOS has no loadable kernel extensions for new products. Apple's
supported way to watch and authorize process level events is the Endpoint
Security framework, used from a system extension that runs as root in user
space. It gives the same kind of control as the Windows handle filter
without any kernel code.

## Entitlement

The client needs `com.apple.developer.endpoint-security.client`. Apple
grants it per developer team on request, after review, and only to the
team that signs the binary. The valkyr project cannot obtain it on behalf
of studios and does not ship a signed build. Each studio:

1. requests the entitlement for its own team in the Apple developer
   account;
2. adds it to a provisioning profile for the system extension bundle id;
3. signs the extension and the containing app with its Developer ID and
   notarizes them (see `sign-and-ship.md`).

Without the entitlement `es_new_client` fails with
`ES_NEW_CLIENT_RESULT_ERR_NOT_ENTITLED`; the agent then reports tier 3 as
unavailable on macOS and the game policy decides what that means.

## Events

| Event | Kind | Use |
|---|---|---|
| `ES_EVENT_TYPE_AUTH_GET_TASK` | authorization | deny `task_for_pid` on the game from anything that is not the game or the agent; this is the macOS path to reading and writing another process's memory |
| `ES_EVENT_TYPE_AUTH_GET_TASK_READ` | authorization | allow (read only port), report |
| `ES_EVENT_TYPE_NOTIFY_GET_TASK_INSPECT`, `NOTIFY_GET_TASK_NAME` | notify | ignored, used by system tools |
| `ES_EVENT_TYPE_NOTIFY_TRACE` | notify | report ptrace attach attempts |
| `ES_EVENT_TYPE_NOTIFY_REMOTE_THREAD_CREATE` | notify | report thread creation in the game by another process |
| `ES_EVENT_TYPE_NOTIFY_EXIT` | notify | disarm when the game exits |

Muting: the client uses inverted target path muting (`es_invert_muting`
with `ES_MUTE_INVERSION_TYPE_TARGET_PATH`, macOS 13 or later) on the game
executable, so it only receives events whose target is the game. Authorization answers are cached with
`es_respond_auth_result(..., cache = true)` only for allow results.

Deadlines: every AUTH event has a deadline; missing it kills the client.
The handler decides with an in memory set of process audit tokens and
never does I/O on the AUTH path.

## Reports

Events are converted to the same `valkyr_sensor_proto` event records as
the Windows driver and signed with the studio report key, so the server
side check is the same on all platforms.

## Removal

The companion app deactivates the system extension with
`OSSystemExtensionRequest.deactivationRequest`, which also asks the user
for confirmation, as macOS requires.

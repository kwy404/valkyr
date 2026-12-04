# Companion app

`valkyr-tray` is a tray (menu bar) icon with a small dashboard window. It
shows the protection state, the history of what was checked, the privacy
page and the tier 3 consent screen. It talks only to the local agent over
the authenticated IPC channel of `valkyr-ipc`, never to the network.

## Stack and why

| Part | Choice | Why |
|---|---|---|
| Tray icon and menu | `tray-icon` and `muda` | One API for the Windows notification area, the macOS menu bar and Linux app indicators. |
| Event loop and window | `tao` | Same maintainers as `tray-icon`, works with it out of the box. |
| Dashboard | `wry` | Uses the web view the OS already ships (WebView2, WKWebView, WebKitGTK), so the binary stays a few MB and needs no bundled browser engine. |
| Icons | SVG rendered at build time with `resvg` | Crisp at every scale, no runtime image decoder. |
| Locale | `sys-locale` | Picks en, pt, es or ja from the OS, with a manual override. |
| Start at login | registry Run key, LaunchAgent, XDG autostart | The native mechanism on each OS, removable from the app. |

Alternatives considered: Tauri (heavier toolchain and bundler for what is a
single window), egui (no native accessibility tree on all platforms, which
matters for screen readers), and native toolkits per platform (three code
bases).

## Interface rules

* Every control is a custom WAI-ARIA widget (switch, radio group, tabs,
  dialog) with keyboard support and visible focus. No native looking form
  controls.
* All text comes from `i18n/{en,pt,es,ja}.json`; a test checks that every
  key exists in all four files.
* The consent screen lists what tier 3 does, what it never does, and the
  one click removal, before the switch can be turned on.

## Code signing

The project publishes unsigned builds only. Each studio signs the app it
ships; see `sign-and-ship.md` and `.github/workflows/companion.yml`.

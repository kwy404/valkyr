# Vendored libraries

Pinned copies, so the dashboard works on a server with no internet access.
They are byte for byte the files published on npm (and on jsDelivr).

| File | Package | Version | License | Source |
|---|---|---|---|---|
| `monsoon-0.2.0.min.css` | `monsooncss` | 0.2.0 | MIT | https://cdn.jsdelivr.net/npm/monsooncss@0.2.0/dist/monsoon.min.css |
| `voodoo-1.1.0.full.min.js` | `voodoojs` | 1.1.0 | MIT | https://cdn.jsdelivr.net/npm/voodoojs@1.1.0/dist/voodoo.full.min.js |
| `glyphfox-1.3.1-icons.json` | `glyphfox` | 1.3.1 | MIT | subset of `dist/icons.json`, drawings only |

To add icons, install glyphfox next to the build (`npm install --no-save glyphfox@1.3.1`)
and run `node tools/vendor-icons.mjs name another-name`.

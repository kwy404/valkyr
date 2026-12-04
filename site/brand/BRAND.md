# Valkyr brand

## The mark

Two swept wings meet in a V. The counter between them is a blade, point down,
standing between the wings. The wings are the optional client and kernel tiers
on either side; the blade is the server, the single authority in the middle.
It reads as a V first, as wings second and as a sword third, and it holds up
as a flat silhouette in one color.

Built on a 64 by 64 grid. Wings: 2 to 62 wide, 4 to 60 tall. Blade: 6 units
wide, with a constant 3 unit gap to the wings on the sides and along the tip.

| File | Use |
| --- | --- |
| `mark.svg` | Primary mark on dark: gold wings, cyan blade |
| `mark-light.svg` | Mark on light: ink wings, amber blade |
| `mark-mono.svg` | One color, `currentColor`, blade kept |
| `mark-compact.svg` | One color, `currentColor`, no blade. Use below 24 px |
| `wordmark.svg` | VALKYR alone, `currentColor` |
| `lockup-horizontal.svg` | Mark plus wordmark, one color, `currentColor` |
| `lockup-horizontal-dark.svg` | Full color lockup for dark backgrounds |
| `lockup-horizontal-light.svg` | Full color lockup for light backgrounds |
| `favicon.svg` | Dark tile with the compact mark |
| `app-icon.svg` | Rounded tile for installers, tray and taskbar |
| `app-icon-{16,32,48,256,512}.png` | Raster exports. 16 uses the compact mark |
| `og-mark.png` | Social card, 1200 by 630 |
| `contact-sheet.png` | Explored directions, final mark, old versus new |

## Wordmark

Custom geometric capitals drawn as paths, no font needed. Cap height 40,
stem 7.5, square terminals, chamfered R bowl, triangular A counter that echoes
the mark. Kerning is set by hand: V and A overlap by 3 units so their
diagonals run parallel; the rest is spaced optically (L to K tighter, K to Y
and Y to R open). In the lockup the cap height is 26 on the 64 unit mark, and
the type starts 16 units after the mark's right wing tip.

## Palette

| Name | Hex | Role |
| --- | --- | --- |
| Night | `#06080c` | Page background |
| Tile | `#0b0f16` | App icon and favicon tile |
| Panel | `#0d1219` | Cards, surfaces |
| Valkyr Gold | `#f5b83d` | Wings, primary accent on dark |
| Blade Cyan | `#3ad7ef` | Blade, secondary accent on dark |
| Frost | `#eef2f7` | Wordmark and text on dark |
| Bone | `#f2f0ea` | Light background |
| Ink | `#0e141d` | Wings and wordmark on light |
| Forge Amber | `#d18a0c` | Blade on light |

Gold and cyan only ever appear together on dark. On light the mark turns to
ink, and amber takes the blade so the accent stays warm.

## Clear space

Keep a margin equal to the blade width times two (12 units on the 64 grid,
roughly a fifth of the mark's height) on every side. For the lockup, measure
the same 12 units from the wing tips and from the wordmark's edges.

## Minimum size

- Full mark with blade: 24 px tall on screen, 8 mm in print.
- Compact mark (no blade): 12 px, 4 mm.
- Horizontal lockup: 20 px tall. Below that use the mark alone.

## Do

- Use the one color versions for embossing, stamping, jerseys and monochrome UI.
- Switch to `mark-compact.svg` for favicons, tray icons and anything under 24 px.
- Keep the blade upright and pointing down.
- Place the full color mark on Night, Panel or Tile; place the light mark on Bone or white.

## Do not

- Add gradients, glows, bevels, outlines or drop shadows.
- Put gold and cyan on a light background.
- Rotate, skew, stretch or mirror the mark.
- Recolor the blade and wings to two colors outside this palette.
- Redraw the wordmark in a live font, or change its spacing.
- Bring back the helmet, feathers or any mascot detail.
- Place the mark on busy imagery without a solid tile behind it.

## Art direction: the hall of judgement

The website treats the server as the witness of every match. The landing
hero draws the mark at monumental size above a polished floor, its wings
built from a fan of blades and its blade turned into the pupil of an eye
that follows the visitor. Players walk the floor with long shadows; when a
player's evidence crosses the kick threshold, a beam falls from the tip of
the blade. The live trial below it is a small simulation of the trust
ledger with the default thresholds of `valkyr.toml`.

- Night: the hall under a gold eclipse. Night `#06080c`, gold wings, cyan blade.
- Day: a bone white piazza at noon. Bone `#f2f0ea`, ink wings, amber blade, warm long shadows.
- Type: Instrument Serif for titles and numerals, Sora for text, JetBrains
  Mono for rules and numbers, Kaisei Tokumin for Japanese titles.
- Sections are numbered chambers (I, II, III) with a single rule above each
  item instead of boxed cards. Live pieces, tables and graphs sit in thin
  frames.
- The illustration may break the mark into blades and echo it in the sky;
  the mark itself, wherever it is used as a logo, follows the rules above.
- With reduced motion both canvases draw one still frame.
- The README banners (`assets/banner-dark.svg`, `assets/banner-light.svg`)
  and the social card (`docs/og.svg`, `docs/og.png`) are still frames of
  the hall, drawn in `site/lib/art.mjs`. The card's PNG needs the site
  fonts, so `scripts/render-og.mjs` renders it in a headless Chrome into
  `site/art/og.png`; the build refuses a card that no longer matches its SVG.

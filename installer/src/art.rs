//! Brand art drawn in code: the valkyr mark (a winged helm) and the
//! animated background (light sweeps and drifting sparks).

use crate::gfx::{linear, poly, radial, rgb, Canvas};
use tiny_skia::{Pixmap, Shader};

/// Brand colors.
pub mod color {
    /// Deep background, top.
    pub const NIGHT: u32 = 0x090d1a;
    /// Deep background, bottom.
    pub const DUSK: u32 = 0x141d3a;
    /// Frost blue accent.
    pub const FROST: u32 = 0x7fd8ff;
    /// Ember gold accent (focus and highlights).
    pub const EMBER: u32 = 0xffbe55;
    /// Steel for the helm.
    pub const STEEL: u32 = 0xc8d2e6;
    /// Primary text.
    pub const TEXT: u32 = 0xeef2fb;
    /// Secondary text.
    pub const MUTED: u32 = 0x9aa6bf;
    /// Panels.
    pub const PANEL: u32 = 0x111830;
    /// Panel borders and tracks.
    pub const LINE: u32 = 0x2b3759;
    /// Errors.
    pub const DANGER: u32 = 0xff6b6b;
    /// Success.
    pub const OK: u32 = 0x67e3a4;
}

type Pt = (f32, f32);

fn mirror(points: &[Pt]) -> Vec<Pt> {
    points.iter().map(|(x, y)| (-x, *y)).collect()
}

fn place(points: &[Pt], cx: f32, cy: f32, s: f32) -> Vec<Pt> {
    points
        .iter()
        .map(|(x, y)| (cx + x * s, cy + y * s))
        .collect()
}

/// Right half outline of the helm, top to chin (unit box about 100 wide).
const HELM_HALF: [Pt; 7] = [
    (0.0, -40.0),
    (15.0, -32.0),
    (23.0, -14.0),
    (24.0, 8.0),
    (17.0, 28.0),
    (5.0, 38.0),
    (0.0, 34.0),
];

/// Wing blades of the right side, root to tip.
const BLADES: [[Pt; 4]; 3] = [
    [(20.0, -18.0), (64.0, -54.0), (55.0, -34.0), (23.0, -7.0)],
    [(23.0, -7.0), (70.0, -30.0), (58.0, -15.0), (24.0, 4.0)],
    [(24.0, 4.0), (64.0, -6.0), (52.0, 5.0), (22.0, 14.0)],
];

/// Eye slit of the right side.
const EYE: [Pt; 4] = [(3.5, -3.0), (18.0, -8.0), (17.0, 0.0), (3.5, 3.0)];
/// Cheek opening of the right side.
const CHEEK: [Pt; 4] = [(4.0, 9.0), (16.0, 6.0), (11.5, 25.0), (4.0, 30.0)];

fn helm_outline() -> Vec<Pt> {
    let mut v: Vec<Pt> = HELM_HALF.to_vec();
    let mut left = mirror(&HELM_HALF);
    left.reverse();
    v.extend(left.into_iter().skip(1).take(HELM_HALF.len() - 2));
    v
}

/// Draws the mark centred at (`cx`, `cy`), `size` pixels wide. `t` drives
/// the light sweep (seconds); `glow` 0..1 controls the halo.
pub fn mark(cv: &mut Canvas, cx: f32, cy: f32, size: f32, t: f32, glow: f32) {
    let s = size / 140.0;
    if glow > 0.0 {
        cv.circle(
            cx,
            cy,
            70.0 * s,
            radial(
                cx,
                cy,
                70.0 * s,
                &[
                    (0.0, rgb(color::FROST, 0.30 * glow)),
                    (0.55, rgb(color::FROST, 0.08 * glow)),
                    (1.0, rgb(color::FROST, 0.0)),
                ],
            ),
        );
    }
    // Wings: three blades per side, lighter towards the tip.
    for side in [1.0f32, -1.0] {
        for (i, blade) in BLADES.iter().enumerate() {
            let pts: Vec<Pt> = blade.iter().map(|(x, y)| (x * side, *y)).collect();
            let p = place(&pts, cx, cy, s);
            let shade = 1.0 - i as f32 * 0.12;
            cv.fill(
                poly(&p),
                linear(
                    p[0].0,
                    p[0].1,
                    p[1].0,
                    p[1].1,
                    &[
                        (0.0, rgb(0x6f7fa3, shade)),
                        (0.6, rgb(color::STEEL, shade)),
                        (1.0, rgb(0xffffff, shade)),
                    ],
                ),
            );
            cv.stroke(poly(&p), 1.0_f32.max(0.8 * s), rgb(color::FROST, 0.55));
        }
    }
    // Helm shell.
    let outline = place(&helm_outline(), cx, cy, s);
    let top = cy - 40.0 * s;
    let bottom = cy + 38.0 * s;
    cv.fill(
        poly(&outline),
        linear(
            cx,
            top,
            cx,
            bottom,
            &[
                (0.0, rgb(0xf4f7ff, 1.0)),
                (0.45, rgb(color::STEEL, 1.0)),
                (1.0, rgb(0x56658a, 1.0)),
            ],
        ),
    );
    // Right half shading: a facet look.
    let right: Vec<Pt> = HELM_HALF.to_vec();
    cv.fill(
        poly(&place(&right, cx, cy, s)),
        Shader::SolidColor(rgb(0x1a2342, 0.18)),
    );
    // Crest ridge.
    cv.fill(
        poly(&place(
            &[
                (0.0, -40.0),
                (2.2, -30.0),
                (1.4, -6.0),
                (-1.4, -6.0),
                (-2.2, -30.0),
            ],
            cx,
            cy,
            s,
        )),
        Shader::SolidColor(rgb(color::EMBER, 0.95)),
    );
    // Visor: eyes and cheek openings.
    let dark = Shader::SolidColor(rgb(0x070a14, 1.0));
    for shape in [&EYE[..], &CHEEK[..]] {
        cv.fill(poly(&place(shape, cx, cy, s)), dark.clone());
        cv.fill(poly(&place(&mirror(shape), cx, cy, s)), dark.clone());
    }
    // Eye glint.
    for side in [1.0f32, -1.0] {
        let g = place(
            &[
                (6.0 * side, -1.5),
                (15.0 * side, -4.8),
                (14.5 * side, -3.0),
                (6.0 * side, 0.2),
            ],
            cx,
            cy,
            s,
        );
        cv.fill(poly(&g), Shader::SolidColor(rgb(color::FROST, 0.9)));
    }
    cv.stroke(poly(&outline), 1.2_f32.max(s), rgb(color::EMBER, 0.8));
    // Moving light sweep over the helm.
    let phase = (t * 0.45).fract();
    let x = cx - 60.0 * s + phase * 120.0 * s;
    cv.fill(
        poly(&outline),
        linear(
            x - 14.0 * s,
            top,
            x + 14.0 * s,
            top + 30.0 * s,
            &[
                (0.0, rgb(0xffffff, 0.0)),
                (0.5, rgb(0xffffff, 0.45)),
                (1.0, rgb(0xffffff, 0.0)),
            ],
        ),
    );
}

/// The animated background with a cached base layer.
pub struct Background {
    base: Pixmap,
}

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 15;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65535.0
}

impl Background {
    /// Renders the static base layer for a canvas size.
    pub fn new(w: u32, h: u32) -> Background {
        let mut cv = Canvas::new(w, h);
        let (wf, hf) = (w as f32, h as f32);
        cv.rect(
            0.0,
            0.0,
            wf,
            hf,
            linear(
                0.0,
                0.0,
                wf * 0.3,
                hf,
                &[(0.0, rgb(color::NIGHT, 1.0)), (1.0, rgb(color::DUSK, 1.0))],
            ),
        );
        // Aurora glow low on the left and an ember glow top right.
        cv.rect(
            0.0,
            0.0,
            wf,
            hf,
            radial(
                wf * 0.12,
                hf * 1.05,
                wf * 0.7,
                &[
                    (0.0, rgb(color::FROST, 0.20)),
                    (1.0, rgb(color::FROST, 0.0)),
                ],
            ),
        );
        cv.rect(
            0.0,
            0.0,
            wf,
            hf,
            radial(
                wf * 0.95,
                -hf * 0.1,
                wf * 0.55,
                &[
                    (0.0, rgb(color::EMBER, 0.12)),
                    (1.0, rgb(color::EMBER, 0.0)),
                ],
            ),
        );
        // Fine diagonal rule lines.
        let mut x = -hf;
        while x < wf {
            cv.stroke(
                poly(&[
                    (x, hf),
                    (x + hf * 0.6, 0.0),
                    (x + hf * 0.6 + 0.5, 0.0),
                    (x + 0.5, hf),
                ]),
                1.0,
                rgb(0xffffff, 0.018),
            );
            x += 36.0;
        }
        Background { base: cv.pm }
    }

    /// Draws the background at time `t` (seconds). `intensity` scales the
    /// sweeps and sparks (full on the splash, calmer behind the pages).
    pub fn draw(&self, cv: &mut Canvas, t: f32, intensity: f32) {
        cv.blit(&self.base);
        let (w, h) = (cv.width(), cv.height());
        // Two light sweeps crossing the window at different speeds.
        for (i, speed) in [(0u32, 0.07f32), (1, 0.045)] {
            let phase = (t * speed + i as f32 * 0.5).fract();
            let x = -w * 0.6 + phase * w * 2.2;
            let band = 120.0 + 60.0 * i as f32;
            let pts = [
                (x, h),
                (x + h * 0.55, 0.0),
                (x + h * 0.55 + band, 0.0),
                (x + band, h),
            ];
            cv.fill(
                poly(&pts),
                linear(
                    x,
                    0.0,
                    x + band,
                    0.0,
                    &[
                        (0.0, rgb(color::FROST, 0.0)),
                        (0.5, rgb(color::FROST, 0.07 * intensity)),
                        (1.0, rgb(color::FROST, 0.0)),
                    ],
                ),
            );
        }
        // Sparks drifting upwards.
        let n = (26.0 + 30.0 * intensity) as u32;
        for i in 0..n {
            let speed = 12.0 + hash(i * 3 + 1) * 30.0;
            let y = h + 10.0 - ((hash(i * 3 + 2) * h + t * speed) % (h + 20.0));
            let x = hash(i * 3) * w + (t * 0.8 + i as f32).sin() * 8.0;
            let flicker = 0.5 + 0.5 * (t * (1.0 + hash(i) * 2.0) + i as f32).sin();
            let r = 0.8 + hash(i * 7) * 1.6;
            let c = if i % 4 == 0 {
                color::EMBER
            } else {
                color::FROST
            };
            let a = (0.15 + 0.45 * flicker) * intensity.max(0.35) * (y / h).clamp(0.2, 1.0);
            cv.circle(x, y, r * 3.0, Shader::SolidColor(rgb(c, a * 0.18)));
            cv.circle(x, y, r, Shader::SolidColor(rgb(c, a)));
        }
    }
}

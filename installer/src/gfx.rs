//! Drawing helpers over tiny-skia plus text rendering with fontdue.

use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

/// Builds a color from `0xRRGGBB` and an alpha in 0..=1.
pub fn rgb(hex: u32, a: f32) -> Color {
    Color::from_rgba8(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

/// A linear gradient shader.
pub fn linear(x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, Color)]) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x1, y1),
        stops
            .iter()
            .map(|(p, c)| GradientStop::new(*p, *c))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(stops[0].1))
}

/// A radial gradient shader.
pub fn radial(cx: f32, cy: f32, r: f32, stops: &[(f32, Color)]) -> Shader<'static> {
    RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        r,
        stops
            .iter()
            .map(|(p, c)| GradientStop::new(*p, *c))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap_or(Shader::SolidColor(stops[0].1))
}

/// Rounded rectangle path.
pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Closed polygon path.
pub fn poly(points: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    pb.move_to(first.0, first.1);
    for p in rest {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish()
}

/// The frame buffer.
pub struct Canvas {
    /// Pixels (premultiplied RGBA).
    pub pm: Pixmap,
}

impl Canvas {
    /// Creates a transparent canvas.
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas {
            pm: Pixmap::new(w, h).expect("canvas size"),
        }
    }

    /// Width in pixels.
    pub fn width(&self) -> f32 {
        self.pm.width() as f32
    }

    /// Height in pixels.
    pub fn height(&self) -> f32 {
        self.pm.height() as f32
    }

    /// Fills a path with a shader.
    pub fn fill(&mut self, path: Option<Path>, shader: Shader<'_>) {
        if let Some(p) = path {
            let paint = Paint {
                shader,
                anti_alias: true,
                ..Paint::default()
            };
            self.pm
                .fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    /// Strokes a path.
    pub fn stroke(&mut self, path: Option<Path>, width: f32, color: Color) {
        if let Some(p) = path {
            let paint = Paint {
                shader: Shader::SolidColor(color),
                anti_alias: true,
                ..Paint::default()
            };
            let st = Stroke {
                width,
                ..Stroke::default()
            };
            self.pm
                .stroke_path(&p, &paint, &st, Transform::identity(), None);
        }
    }

    /// Fills an axis aligned rectangle.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, shader: Shader<'_>) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            let paint = Paint {
                shader,
                anti_alias: false,
                ..Paint::default()
            };
            self.pm.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    /// Fills a rounded rectangle.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, shader: Shader<'_>) {
        self.fill(rrect_path(x, y, w, h, r), shader);
    }

    /// Strokes a rounded rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Color) {
        self.stroke(rrect_path(x, y, w, h, r), width, c);
    }

    /// Fills a circle.
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, shader: Shader<'_>) {
        self.fill(PathBuilder::from_circle(cx, cy, r), shader);
    }

    /// Copies a same sized pixmap over the canvas.
    pub fn blit(&mut self, src: &Pixmap) {
        if src.width() == self.pm.width() && src.height() == self.pm.height() {
            self.pm.data_mut().copy_from_slice(src.data());
        }
    }

    /// Converts to `0x00RRGGBB` words (for the window frame buffer).
    pub fn to_u32(&self, out: &mut Vec<u32>) {
        out.clear();
        out.extend(
            self.pm
                .data()
                .chunks_exact(4)
                .map(|p| (u32::from(p[0]) << 16) | (u32::from(p[1]) << 8) | u32::from(p[2])),
        );
    }

    /// Straight alpha RGBA bytes.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.pm.data().len());
        for p in self.pm.pixels() {
            let c = p.demultiply();
            v.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        v
    }

    /// RGB bytes (alpha dropped).
    pub fn to_rgb(&self) -> Vec<u8> {
        self.pm
            .data()
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    }
}

struct Glyph {
    w: usize,
    h: usize,
    xmin: i32,
    ymin: i32,
    advance: f32,
    bitmap: Vec<u8>,
}

/// Fonts: the embedded Latin font plus an optional system font for
/// scripts the embedded subset does not cover (Japanese).
pub struct Fonts {
    fonts: Vec<fontdue::Font>,
    cache: HashMap<(usize, char, u32), Glyph>,
}

/// The embedded font (Inter, SIL Open Font License 1.1, Latin subset).
pub const EMBEDDED_FONT: &[u8] = include_bytes!("../assets/Inter-Regular-subset.ttf");

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    /// Loads the embedded font and, when found, a system CJK fallback.
    pub fn new() -> Fonts {
        let mut fonts =
            vec![
                fontdue::Font::from_bytes(EMBEDDED_FONT, fontdue::FontSettings::default())
                    .expect("embedded font"),
            ];
        if let Some(f) = load_cjk_fallback() {
            fonts.push(f);
        }
        Fonts {
            fonts,
            cache: HashMap::new(),
        }
    }

    /// True when some loaded font has a glyph for `c`.
    pub fn covers(&self, c: char) -> bool {
        self.fonts.iter().any(|f| f.lookup_glyph_index(c) != 0)
    }

    /// True when every character of `s` can be drawn.
    pub fn covers_str(&self, s: &str) -> bool {
        s.chars().all(|c| c.is_whitespace() || self.covers(c))
    }

    fn font_for(&self, c: char) -> usize {
        self.fonts
            .iter()
            .position(|f| f.lookup_glyph_index(c) != 0)
            .unwrap_or(0)
    }

    fn glyph(&mut self, c: char, px: f32) -> &Glyph {
        let fi = self.font_for(c);
        let key = (fi, c, (px * 4.0).round() as u32);
        let fonts = &self.fonts;
        self.cache.entry(key).or_insert_with(|| {
            let (m, bitmap) = fonts[fi].rasterize(c, px);
            Glyph {
                w: m.width,
                h: m.height,
                xmin: m.xmin,
                ymin: m.ymin,
                advance: m.advance_width,
                bitmap,
            }
        })
    }

    /// Width of a single line.
    pub fn measure(&mut self, text: &str, px: f32) -> f32 {
        text.chars().map(|c| self.glyph(c, px).advance).sum()
    }

    /// Draws one line with its baseline at `y`; returns the width.
    pub fn draw(
        &mut self,
        cv: &mut Canvas,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        color: Color,
    ) -> f32 {
        let mut pen = x;
        let (cw, ch) = (cv.pm.width() as i32, cv.pm.height() as i32);
        let data = cv.pm.data_mut();
        let (sr, sg, sb, sa) = (color.red(), color.green(), color.blue(), color.alpha());
        for c in text.chars() {
            let g = self.glyph(c, px);
            let gx = pen.round() as i32 + g.xmin;
            let gy = y.round() as i32 - g.ymin - g.h as i32;
            for row in 0..g.h as i32 {
                let py = gy + row;
                if py < 0 || py >= ch {
                    continue;
                }
                for col in 0..g.w as i32 {
                    let px_ = gx + col;
                    if px_ < 0 || px_ >= cw {
                        continue;
                    }
                    let cov = g.bitmap[(row as usize) * g.w + col as usize];
                    if cov == 0 {
                        continue;
                    }
                    let a = f32::from(cov) / 255.0 * sa;
                    let i = ((py * cw + px_) * 4) as usize;
                    let d = &mut data[i..i + 4];
                    let inv = 1.0 - a;
                    d[0] = (sr * 255.0 * a + f32::from(d[0]) * inv) as u8;
                    d[1] = (sg * 255.0 * a + f32::from(d[1]) * inv) as u8;
                    d[2] = (sb * 255.0 * a + f32::from(d[2]) * inv) as u8;
                    d[3] = (255.0 * a + f32::from(d[3]) * inv) as u8;
                }
            }
            pen += g.advance;
        }
        pen - x
    }

    /// Draws with a slightly heavier weight (two passes).
    pub fn draw_bold(
        &mut self,
        cv: &mut Canvas,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        color: Color,
    ) -> f32 {
        self.draw(cv, text, x + px / 30.0, y, px, color);
        self.draw(cv, text, x, y, px, color)
    }

    /// Draws text with extra spacing between letters.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_spaced(
        &mut self,
        cv: &mut Canvas,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        spacing: f32,
        color: Color,
    ) {
        let mut pen = x;
        let mut buf = [0u8; 4];
        for c in text.chars() {
            let s = c.encode_utf8(&mut buf);
            pen += self.draw_bold(cv, s, pen, y, px, color) + spacing;
        }
    }

    /// Width of spaced text.
    pub fn measure_spaced(&mut self, text: &str, px: f32, spacing: f32) -> f32 {
        let n = text.chars().count() as f32;
        self.measure(text, px) + spacing * (n - 1.0).max(0.0)
    }

    /// Splits text into lines no wider than `max_w`. Latin words stay
    /// whole; CJK text may break between any two characters.
    pub fn wrap(&mut self, text: &str, px: f32, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for tok in tokens(para) {
                let candidate = format!("{line}{tok}");
                if !line.trim().is_empty() && self.measure(candidate.trim_end(), px) > max_w {
                    lines.push(line.trim_end().to_string());
                    line = tok.trim_start().to_string();
                } else {
                    line = candidate;
                }
            }
            lines.push(line.trim_end().to_string());
        }
        lines
    }
}

fn is_cjk(c: char) -> bool {
    matches!(u32::from(c), 0x3000..=0x30ff | 0x3400..=0x9fff | 0xff00..=0xffef)
}

fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if is_cjk(c) {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(c.to_string());
        } else if c == ' ' {
            cur.push(c);
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    // Keep closing punctuation with the previous token.
    let mut merged: Vec<String> = Vec::new();
    for t in out {
        if t.chars().all(|c| "、。，．・」』）)".contains(c)) {
            if let Some(last) = merged.last_mut() {
                last.push_str(&t);
                continue;
            }
        }
        merged.push(t);
    }
    merged
}

/// System fonts with Japanese coverage, tried in order. These are read at
/// run time from the user's own system and never redistributed.
fn cjk_candidates() -> Vec<(std::path::PathBuf, u32)> {
    let mut v = Vec::new();
    if cfg!(windows) {
        let root = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into())
            .join("Fonts");
        for (f, i) in [
            ("YuGothM.ttc", 0),
            ("YuGothR.ttc", 0),
            ("meiryo.ttc", 0),
            ("msgothic.ttc", 0),
        ] {
            v.push((root.join(f), i));
        }
    } else if cfg!(target_os = "macos") {
        for f in [
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/Library/Fonts/Arial Unicode.ttf",
        ] {
            v.push((f.into(), 0));
        }
    } else {
        for f in [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
            "/usr/share/fonts/truetype/takao-gothic/TakaoPGothic.ttf",
            "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf",
        ] {
            v.push((f.into(), 0));
        }
    }
    v
}

fn load_cjk_fallback() -> Option<fontdue::Font> {
    for (path, index) in cjk_candidates() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let settings = fontdue::FontSettings {
            collection_index: index,
            ..fontdue::FontSettings::default()
        };
        if let Ok(f) = fontdue::Font::from_bytes(bytes, settings) {
            if f.lookup_glyph_index('日') != 0 && f.lookup_glyph_index('あ') != 0 {
                return Some(f);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_font_covers_latin_languages() {
        let f = fontdue::Font::from_bytes(EMBEDDED_FONT, fontdue::FontSettings::default()).unwrap();
        for src in [
            include_str!("../i18n/en.json"),
            include_str!("../i18n/pt.json"),
            include_str!("../i18n/es.json"),
        ] {
            let m: std::collections::BTreeMap<String, String> = serde_json::from_str(src).unwrap();
            for (k, v) in m {
                for c in v.chars().filter(|c| !c.is_whitespace()) {
                    assert!(f.lookup_glyph_index(c) != 0, "{c:?} in {k}");
                }
            }
        }
        for name in ["English", "Português", "Español"] {
            assert!(name.chars().all(|c| f.lookup_glyph_index(c) != 0));
        }
    }

    #[test]
    fn wrap_breaks_lines() {
        let mut f = Fonts::new();
        let lines = f.wrap("one two three four five six seven", 16.0, 80.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| !l.starts_with(' ')));
        assert_eq!(tokens("日本語。"), vec!["日", "本", "語。"]);
    }
}

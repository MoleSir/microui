//! tiny-skia rendering backend for microui.
//!
//! Renders microui command lists into a [`tiny_skia::Pixmap`] — a pure-Rust
//! pixel buffer with zero system dependencies.  Text is rasterised via
//! [`fontdue`].
//!
//! # Example
//!
//! ```ignore
//! let font_data = std::fs::read("font.ttf")?;
//! let font_metrics = fontdue::Font::from_bytes(font_data.clone(), Default::default())?;
//! let font_render = fontdue::Font::from_bytes(font_data, Default::default())?;
//!
//! let metrics = TinySkiaFontMetrics::new(font_metrics, 16.0);
//! let mut ui = Ui::new(Box::new(metrics));
//! // … build UI …
//!
//! let mut pixmap = Pixmap::new(800, 600).unwrap();
//! let mut backend = TinySkiaBackend::new(&mut pixmap, &font_render, 16.0);
//! backend.render(&ui.ctx);
//! pixmap.save_png("frame.png")?;
//! ```

use crate::backend::RenderingBackend;
use crate::{Color as MuColor, Font as MuFont, FontMetrics, Icon, Rect, Vec2};
use fontdue::Font as DueFont;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Shader, Stroke, Transform};

// ══════════════════════════════════════════════════════════════════════════════
// TinySkiaFontMetrics
// ══════════════════════════════════════════════════════════════════════════════

/// [`FontMetrics`] implementation backed by [`fontdue`].
///
/// Owns the font so the trait object `Box<dyn FontMetrics>` remains `'static`.
pub struct TinySkiaFontMetrics {
    font: DueFont,
    font_size: f32,
}

impl TinySkiaFontMetrics {
    pub fn new(font: DueFont, font_size: f32) -> Self {
        Self { font, font_size }
    }
}

impl FontMetrics for TinySkiaFontMetrics {
    fn text_width(&self, _font: MuFont, text: &str) -> i32 {
        let px = self.font_size;
        let total: f32 = text
            .chars()
            .map(|ch| {
                let (metrics, _bitmap) = self.font.rasterize(ch, px);
                metrics.advance_width
            })
            .sum();
        total.ceil() as i32
    }

    fn text_height(&self, _font: MuFont) -> i32 {
        // fontdue doesn't expose a simple line-height metric across all
        // versions; 1.2× em is a standard approximation.
        (self.font_size * 1.2).ceil() as i32
    }
}

// ══════════════════════════════════════════════════════════════════════════════
// TinySkiaBackend
// ══════════════════════════════════════════════════════════════════════════════

/// tiny-skia rendering backend.
///
/// Borrows a [`Pixmap`] (the pixel buffer) and a [`fontdue::Font`] (for text
/// rasterisation).  Implements [`RenderingBackend`] so you can call
/// [`render`](RenderingBackend::render) to draw the entire microui command
/// list.
pub struct TinySkiaBackend<'a> {
    pixmap: &'a mut Pixmap,
    font: &'a DueFont,
    font_size: f32,
    /// Current clipping rectangle.  microui's `Context` already intersects
    /// nested clip rects, so we only need to track the most recent one.
    clip_rect: Option<Rect>,
}

impl<'a> TinySkiaBackend<'a> {
    pub fn new(pixmap: &'a mut Pixmap, font: &'a DueFont, font_size: f32) -> Self {
        Self {
            pixmap,
            font,
            font_size,
            clip_rect: None,
        }
    }

    // -- helpers ---------------------------------------------------------------

    /// Convert a microui [`MuColor`] to a tiny-skia [`tiny_skia::Color`].
    fn ts_color(mu: MuColor) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(mu.r, mu.g, mu.b, mu.a)
    }

    /// Build a [`Paint`] from a microui colour.
    fn ts_paint(mu: MuColor, anti_alias: bool) -> Paint<'static> {
        Paint {
            shader: Shader::SolidColor(Self::ts_color(mu)),
            anti_alias,
            ..Default::default()
        }
    }

    /// Intersect `rect` with the current clipping rectangle (if any).
    /// Returns `true` when there is still visible area.
    fn clip(&self, rect: &mut Rect) -> bool {
        if let Some(cr) = self.clip_rect {
            *rect = rect.intersect(cr);
        }
        rect.w > 0 && rect.h > 0
    }

    /// Convert a microui [`Rect`] (i32) to a tiny-skia [`tiny_skia::Rect`]
    /// (f32).  Returns `None` when the microui rect is degenerate.
    fn to_ts_rect(r: Rect) -> Option<tiny_skia::Rect> {
        if r.w <= 0 || r.h <= 0 {
            return None;
        }
        tiny_skia::Rect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
    }
}

impl RenderingBackend for TinySkiaBackend<'_> {
    // ── draw_rect ─────────────────────────────────────────────────────────

    fn draw_rect(&mut self, mut rect: Rect, color: MuColor) {
        if !self.clip(&mut rect) {
            return;
        }
        let ts_rect = match Self::to_ts_rect(rect) {
            Some(r) => r,
            None => return,
        };
        let paint = Self::ts_paint(color, false); // anti_alias off for crisp UI
        self.pixmap
            .fill_rect(ts_rect, &paint, Transform::identity(), None);
    }

    // ── draw_text ─────────────────────────────────────────────────────────

    fn draw_text(&mut self, _font: MuFont, text: &str, pos: Vec2, color: MuColor) {
        let px = self.font_size;

        // Snapshot dimensions before we borrow pixmap mutably.
        let pix_w = self.pixmap.width() as i32;
        let pix_h = self.pixmap.height() as i32;

        if text.is_empty() {
            return;
        }

        let mut cursor_x = pos.x as f32;

        // Pre-calculate text bounding box for quick clip-rejection of the
        // entire text run.
        let text_h = self.font_size.ceil() as i32;
        if let Some(cr) = self.clip_rect {
            if pos.y + text_h <= cr.y || pos.y >= cr.y + cr.h {
                // Text is completely above or below the clip rect — skip.
                return;
            }
        }

        for ch in text.chars() {
            let (metrics, bitmap) = self.font.rasterize(ch, px);

            if bitmap.is_empty() {
                // Space / control character — still advance the cursor.
                cursor_x += metrics.advance_width;
                continue;
            }

            let glyph_w = metrics.width as i32;
            let glyph_h = metrics.height as i32;

            // Glyph pixel placement:
            //   xmin = offset of the left edge from the pen position
            //   ymin = offset of the bottom of the glyph from the baseline
            // (both can be negative — e.g. for bearings above/left of origin).
            let gl_x = (cursor_x + metrics.xmin as f32).floor() as i32;
            let gl_y = (pos.y as f32 + metrics.ymin as f32).floor() as i32;

            // Advance cursor for the next glyph.
            cursor_x += metrics.advance_width;

            // Determine the visible portion (glyph ∩ clip_rect ∩ pixmap).
            let mut src_x = 0i32;
            let mut src_y = 0i32;
            let mut draw_w = glyph_w;
            let mut draw_h = glyph_h;
            let mut dst_x = gl_x;
            let mut dst_y = gl_y;

            // Clip left edge.
            if dst_x < 0 {
                let cut = -dst_x;
                src_x += cut;
                draw_w -= cut;
                dst_x = 0;
            }
            // Clip top edge.
            if dst_y < 0 {
                let cut = -dst_y;
                src_y += cut;
                draw_h -= cut;
                dst_y = 0;
            }

            // Clip to clip_rect.
            if let Some(cr) = self.clip_rect {
                if dst_x < cr.x {
                    let cut = cr.x - dst_x;
                    src_x += cut;
                    draw_w -= cut;
                    dst_x = cr.x;
                }
                if dst_y < cr.y {
                    let cut = cr.y - dst_y;
                    src_y += cut;
                    draw_h -= cut;
                    dst_y = cr.y;
                }
                let right_edge = dst_x + draw_w;
                if right_edge > cr.x + cr.w {
                    draw_w -= right_edge - (cr.x + cr.w);
                }
                let bottom_edge = dst_y + draw_h;
                if bottom_edge > cr.y + cr.h {
                    draw_h -= bottom_edge - (cr.y + cr.h);
                }
            }

            // Clip right / bottom against pixmap bounds.
            if dst_x + draw_w > pix_w {
                draw_w = pix_w - dst_x;
            }
            if dst_y + draw_h > pix_h {
                draw_h = pix_h - dst_y;
            }

            if draw_w <= 0 || draw_h <= 0 {
                continue; // fully clipped
            }
            if src_x < 0 || src_y < 0 {
                continue; // safety (shouldn't happen with the logic above)
            }

            // ----- pixel blending --------------------------------------------------
            let pixels = self.pixmap.pixels_mut();
            let stride = pix_w as usize;

            for row in 0..draw_h as usize {
                let bm_row = (src_y as usize + row) * metrics.width;
                let px_row = (dst_y as usize + row) * stride + dst_x as usize;

                for col in 0..draw_w as usize {
                    let coverage = bitmap[bm_row + src_x as usize + col];
                    if coverage == 0 {
                        continue;
                    }

                    let dst = pixels[px_row + col];

                    // Convert destination from premultiplied → straight.
                    let da = dst.alpha() as u32;
                    let (dr, dg, db) = if da == 0 {
                        (0u32, 0u32, 0u32)
                    } else {
                        (
                            dst.red() as u32 * 255 / da,
                            dst.green() as u32 * 255 / da,
                            dst.blue() as u32 * 255 / da,
                        )
                    };

                    // Source colour (straight / non-premultiplied).
                    let sa = color.a as u32 * coverage as u32 / 255;
                    let sr = color.r as u32;
                    let sg = color.g as u32;
                    let sb = color.b as u32;

                    // Source-over compositing (straight-alpha space).
                    let inv_sa = 255 - sa;
                    let oa = sa + inv_sa * da / 255;
                    if oa == 0 {
                        pixels[px_row + col] = PremultipliedColorU8::TRANSPARENT;
                        continue;
                    }
                    let or = (sa * sr + inv_sa * dr * da / 255) / oa;
                    let og = (sa * sg + inv_sa * dg * da / 255) / oa;
                    let ob = (sa * sb + inv_sa * db * da / 255) / oa;

                    pixels[px_row + col] = PremultipliedColorU8::from_rgba(
                        or as u8,
                        og as u8,
                        ob as u8,
                        oa as u8,
                    )
                    .unwrap_or(PremultipliedColorU8::TRANSPARENT);
                }
            }
        }
    }

    // ── draw_icon ─────────────────────────────────────────────────────────

    fn draw_icon(&mut self, id: Icon, rect: Rect, color: MuColor) {
        // Quick clip-reject on the bounding box.
        let mut r = rect;
        if !self.clip(&mut r) {
            return;
        }
        let r = rect; // use original coordinates for drawing

        let paint = Self::ts_paint(color, true);
        let stroke = Stroke {
            width: 1.5,
            ..Default::default()
        };

        match id {
            Icon::Close => {
                let pad = 4;
                // Diagonal 1
                let mut pb = PathBuilder::new();
                pb.move_to((r.x + pad) as f32, (r.y + pad) as f32);
                pb.line_to((r.x + r.w - pad) as f32, (r.y + r.h - pad) as f32);
                if let Some(path) = pb.finish() {
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke,
                        Transform::identity(),
                        None,
                    );
                }
                // Diagonal 2
                let mut pb = PathBuilder::new();
                pb.move_to((r.x + r.w - pad) as f32, (r.y + pad) as f32);
                pb.line_to((r.x + pad) as f32, (r.y + r.h - pad) as f32);
                if let Some(path) = pb.finish() {
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke,
                        Transform::identity(),
                        None,
                    );
                }
            }
            Icon::Check => {
                let mut pb = PathBuilder::new();
                pb.move_to((r.x + 3) as f32, (r.y + r.h / 2) as f32);
                pb.line_to((r.x + r.w / 2) as f32, (r.y + r.h - 4) as f32);
                pb.line_to((r.x + r.w - 4) as f32, (r.y + 4) as f32);
                if let Some(path) = pb.finish() {
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke,
                        Transform::identity(),
                        None,
                    );
                }
            }
            Icon::Collapsed => {
                let x = r.x as f32 + 4.0;
                let y = r.y as f32 + 4.0;
                let w = (r.w - 8) as f32;
                let h = (r.h - 8) as f32;
                let mut pb = PathBuilder::new();
                pb.move_to(x, y);
                pb.line_to(x, y + h);
                pb.line_to(x + w, y + h / 2.0);
                if let Some(path) = pb.finish() {
                    self.pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
            Icon::Expanded => {
                let x = r.x as f32 + 4.0;
                let y = r.y as f32 + 4.0;
                let w = (r.w - 8) as f32;
                let h = (r.h - 8) as f32;
                let mut pb = PathBuilder::new();
                pb.move_to(x, y);
                pb.line_to(x + w, y);
                pb.line_to(x + w / 2.0, y + h);
                if let Some(path) = pb.finish() {
                    self.pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
            Icon::Max => {}
        }
    }

    // ── clipping ──────────────────────────────────────────────────────────

    fn begin_clip(&mut self, rect: Rect) {
        self.clip_rect = Some(rect);
    }

    fn end_clip(&mut self) {
        self.clip_rect = None;
    }
}

//! tiny-skia rendering demo for microui.
//!
//! Renders a single frame of the microui UI into a pixel buffer and saves it as
//! `output.png`.  No windowing library required — tiny-skia is a pure-Rust
//! software rasteriser.
//!
//! # Build & Run
//!
//! ```sh
//! cargo run --example tiny_skia_demo --features tiny-skia-backend
//! # → output.png  (open with any image viewer)
//!
//! # Custom font:
//! cargo run --example tiny_skia_demo --features tiny-skia-backend -- /path/to/font.ttf
//! ```

use microui::backend::tiny_skia::{TinySkiaBackend, TinySkiaFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::{Ui, WithFrame, WithWidget};
use microui::{Rect, Res};
use std::env;

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Default font paths to try, in order.
const FONT_CANDIDATES: &[&str] = &[
    // Linux
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    // macOS
    "/System/Library/Fonts/Helvetica.ttc",
    "/Library/Fonts/Arial.ttf",
    // Windows (via WSL or native)
    "/mnt/c/Windows/Fonts/arial.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
];

fn load_font(path: Option<&str>) -> Result<Vec<u8>, String> {
    if let Some(p) = path {
        return std::fs::read(p).map_err(|e| format!("cannot read '{}': {}", p, e));
    }
    for candidate in FONT_CANDIDATES {
        if let Ok(data) = std::fs::read(candidate) {
            eprintln!("Using font: {}", candidate);
            return Ok(data);
        }
    }
    Err(format!(
        "No font found. Tried: {}\nPass a font path as the first argument.",
        FONT_CANDIDATES.join(", ")
    ))
}

// ── Main ──────────────────────────────────────────────────────────────────────

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Load font
    let font_path = env::args().nth(1);
    let font_data = load_font(font_path.as_deref())?;

    // Create two fontdue::Font instances from the same font data.
    // TinySkiaFontMetrics must own its font (Box<dyn FontMetrics> requires
    // 'static); TinySkiaBackend borrows a reference.  Cloning the Vec<u8>
    // is harmless — fontdue copies what it needs internally.
    let font_metrics =
        fontdue::Font::from_bytes(font_data.clone(), fontdue::FontSettings::default())
            .map_err(|e| format!("font parse error: {:?}", e))?;
    let font_render =
        fontdue::Font::from_bytes(font_data, fontdue::FontSettings::default())
            .map_err(|e| format!("font parse error: {:?}", e))?;

    // 2. Set up microui
    const FONT_SIZE: f32 = 16.0;
    let metrics = TinySkiaFontMetrics::new(font_metrics, FONT_SIZE);
    let mut ui = Ui::new(Box::new(metrics));
    ui.style.title_height = FONT_SIZE as i32 + 8;
    ui.style.size.y = FONT_SIZE as i32 + 8;

    // 3. Application state (mirrors raylib_demo)
    let mut r = 74.0_f32;
    let mut g = 74.0_f32;
    let mut b = 74.0_f32;
    let mut checks = [false; 3];

    // 4. Build UI — same layout as the raylib demo
    let _ = ui.begin(|ui| {
        // ── Demo Window ──────────────────────────────────────────────────
        ui.window("Demo Window", Rect::new(20, 20, 580, 500), |win| {
            if win.header("Buttons & Popup")?.contains(Res::ACTIVE) {
                win.row_layout(&[200, -1], 0, |layout| {
                    layout.label("Action:")?;
                    layout.button("Button 1")?;
                    layout.label("Popup:")?;
                    if layout.button("Button 2")?.contains(Res::SUBMIT) {
                        layout.open_popup("My popup")?;
                    }
                    Ok(())
                })?;

                win.popup("My popup", |popup| {
                    popup.label("Hello world!")?;
                    Ok(())
                })?;
            }

            if win.header("Tree & Text")?.contains(Res::ACTIVE) {
                win.row_layout(&[280, -1], 0, |layout| {
                    layout.column_layout(|col| {
                        col.treenode("Group 1", |tn| {
                            tn.treenode("Nested A", |tn| {
                                tn.label("Hello")?;
                                tn.label("World")?;
                                Ok(())
                            })?;
                            tn.treenode("Nested B", |tn| {
                                tn.button("Btn 1")?;
                                tn.button("Btn 2")?;
                                Ok(())
                            })?;
                            Ok(())
                        })?;

                        col.treenode("Group 2", |tn| {
                            tn.row_layout(&[120, -1], 0, |layout| {
                                layout.button("A")?;
                                layout.button("B")?;
                                layout.button("C")?;
                                Ok(())
                            })?;
                            Ok(())
                        })?;

                        col.treenode("Group 3", |tn| {
                            tn.checkbox("Checkbox 1", &mut checks[0])?;
                            tn.checkbox("Checkbox 2", &mut checks[1])?;
                            tn.checkbox("Checkbox 3", &mut checks[2])?;
                            Ok(())
                        })?;

                        Ok(())
                    })?;
                    Ok(())
                })?;

                win.column_layout(|col| {
                    col.label(
                        "Lorem ipsum dolor sit amet, consectetur \
                         adipiscing elit. Sed do eiusmod tempor \
                         incididunt ut labore et dolore magna aliqua.",
                    )?;
                    Ok(())
                })?;
            }

            Ok(())
        })?;

        // ── Sliders Window ───────────────────────────────────────────────
        ui.window("Adjust Color", Rect::new(620, 20, 440, 300), |win| {
            win.row_layout(&[100, -1], 0, |layout| {
                layout.label("Red:")?;
                layout.slider(&mut r, 0.0, 255.0)?;

                layout.label("Green:")?;
                layout.slider(&mut g, 0.0, 255.0)?;

                layout.label("Blue:")?;
                layout.slider(&mut b, 0.0, 255.0)?;

                Ok(())
            })?;

            win.row_layout(&[100, 40], 0, |layout| {
                layout.label("Preview:")?;
                Ok(())
            })?;

            Ok(())
        })?;

        Ok(())
    });

    // 5. Create pixel buffer and render
    let mut pixmap = tiny_skia::Pixmap::new(1200, 800)
        .ok_or("failed to allocate pixmap")?;

    // Background fill
    let bg_paint = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(74, 74, 74, 255)),
        anti_alias: false,
        ..Default::default()
    };
    let full = tiny_skia::Rect::from_xywh(0.0, 0.0, 1200.0, 800.0).unwrap();
    pixmap.fill_rect(full, &bg_paint, tiny_skia::Transform::identity(), None);

    // Draw colour preview swatch (outside microui command list)
    let swatch_color = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(
            r as u8, g as u8, b as u8, 255,
        )),
        anti_alias: false,
        ..Default::default()
    };
    let swatch = tiny_skia::Rect::from_xywh(620.0 + 100.0 + 8.0, 128.0, 36.0, 20.0).unwrap();
    pixmap.fill_rect(swatch, &swatch_color, tiny_skia::Transform::identity(), None);

    // Render microui commands
    let mut backend = TinySkiaBackend::new(&mut pixmap, &font_render, FONT_SIZE);
    backend.render(&ui.ctx);

    // 6. Save
    pixmap
        .save_png("output.png")
        .map_err(|e| format!("PNG save error: {:?}", e))?;
    println!("Saved output.png  (r={:.0} g={:.0} b={:.0})", r, g, b);

    Ok(())
}

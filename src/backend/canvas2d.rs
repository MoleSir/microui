use crate::backend::RenderingBackend;
use crate::{Color as MuColor, Font as MuFont, FontMetrics, Icon, Key, MouseBtn, Rect, Vec2};
use web_sys::{CanvasRenderingContext2d, KeyboardEvent, MouseEvent, WheelEvent};

// ============================================================================
// CanvasFontMetrics
// ============================================================================

/// [`FontMetrics`] implementation backed by the Canvas 2D `measureText` API.
///
/// The canvas context is cloned internally (JS objects are cheap to clone), so
/// this struct owns its own reference.
pub struct CanvasFontMetrics {
    ctx: CanvasRenderingContext2d,
    font_size: i32,
    font_family: String,
}

impl CanvasFontMetrics {
    pub fn new(ctx: &CanvasRenderingContext2d, font_size: i32, font_family: &str) -> Self {
        Self {
            ctx: ctx.clone(),
            font_size,
            font_family: font_family.to_owned(),
        }
    }

    fn font_string(&self) -> String {
        format!("{}px {}", self.font_size, self.font_family)
    }
}

impl FontMetrics for CanvasFontMetrics {
    fn text_width(&self, _font: MuFont, text: &str) -> i32 {
        self.ctx.set_font(&self.font_string());
        self.ctx
            .measure_text(text)
            .map(|m| m.width().ceil() as i32)
            .unwrap_or(0)
    }

    fn text_height(&self, _font: MuFont) -> i32 {
        // Canvas doesn't expose text height directly; 1.2× em is a standard
        // approximation for the default line-height.
        ((self.font_size as f64) * 1.2).ceil() as i32
    }
}

// ============================================================================
// CanvasBackend
// ============================================================================

/// Canvas 2D rendering backend for the browser (Wasm).
///
/// Wraps a [`CanvasRenderingContext2d`] and implements [`RenderingBackend`].
///
/// # Example
///
/// ```ignore
/// let canvas: HtmlCanvasElement = document.get_element_by_id("canvas").unwrap().dyn_into()?;
/// let ctx = canvas.get_context("2d")?.unwrap().dyn_into::<CanvasRenderingContext2d>()?;
///
/// let mut backend = CanvasBackend::new(&ctx, 16, "sans-serif");
/// backend.render(&microui_ctx);
/// ```
pub struct CanvasBackend<'a> {
    ctx: &'a CanvasRenderingContext2d,
    font_size: i32,
    font_family: String,
}

impl<'a> CanvasBackend<'a> {
    pub fn new(ctx: &'a CanvasRenderingContext2d, font_size: i32, font_family: &str) -> Self {
        Self {
            ctx,
            font_size,
            font_family: font_family.to_owned(),
        }
    }

    fn font_string(&self) -> String {
        format!("{}px {}", self.font_size, self.font_family)
    }

    fn color_str(color: MuColor) -> String {
        format!(
            "rgba({},{},{},{})",
            color.r,
            color.g,
            color.b,
            color.a as f64 / 255.0
        )
    }

    fn set_fill(&self, color: MuColor) {
        let s = Self::color_str(color);
        self.ctx.set_fill_style_str(&s);
        self.ctx.set_stroke_style_str(&s);
    }
}

impl RenderingBackend for CanvasBackend<'_> {
    fn draw_rect(&mut self, rect: Rect, color: MuColor) {
        self.set_fill(color);
        self.ctx
            .fill_rect(rect.x as f64, rect.y as f64, rect.w as f64, rect.h as f64);
    }

    fn draw_text(&mut self, _font: MuFont, text: &str, pos: Vec2, color: MuColor) {
        self.set_fill(color);
        self.ctx.set_font(&self.font_string());
        // Canvas fill_text baseline is alphabetic; adjust y down by the ascent
        // so pos.y = top of the text bounding box.
        let y = pos.y as f64 + self.font_size as f64;
        // fill_text only fails on OOM or invalid state — safe to unwrap.
        self.ctx
            .fill_text(text, pos.x as f64, y)
            .unwrap();
    }

    fn draw_icon(&mut self, id: Icon, rect: Rect, color: MuColor) {
        self.set_fill(color);
        let ctx = self.ctx;
        let r = rect;

        match id {
            Icon::Close => {
                let pad = 4;
                ctx.begin_path();
                ctx.move_to((r.x + pad) as f64, (r.y + pad) as f64);
                ctx.line_to((r.x + r.w - pad) as f64, (r.y + r.h - pad) as f64);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to((r.x + r.w - pad) as f64, (r.y + pad) as f64);
                ctx.line_to((r.x + pad) as f64, (r.y + r.h - pad) as f64);
                ctx.stroke();
            }
            Icon::Check => {
                ctx.begin_path();
                ctx.move_to((r.x + 3) as f64, (r.y + r.h / 2) as f64);
                ctx.line_to((r.x + r.w / 2) as f64, (r.y + r.h - 4) as f64);
                ctx.line_to((r.x + r.w - 4) as f64, (r.y + 4) as f64);
                ctx.stroke();
            }
            Icon::Collapsed => {
                let x = r.x as f64 + 4.0;
                let y = r.y as f64 + 4.0;
                let w = (r.w - 8) as f64;
                let h = (r.h - 8) as f64;
                ctx.begin_path();
                ctx.move_to(x, y);
                ctx.line_to(x, y + h);
                ctx.line_to(x + w, y + h / 2.0);
                ctx.close_path();
                ctx.fill();
            }
            Icon::Expanded => {
                let x = r.x as f64 + 4.0;
                let y = r.y as f64 + 4.0;
                let w = (r.w - 8) as f64;
                let h = (r.h - 8) as f64;
                ctx.begin_path();
                ctx.move_to(x, y);
                ctx.line_to(x + w, y);
                ctx.line_to(x + w / 2.0, y + h);
                ctx.close_path();
                ctx.fill();
            }
            Icon::Max => {}
        }
    }

    fn begin_clip(&mut self, rect: Rect) {
        self.ctx.save();
        self.ctx.begin_path();
        self.ctx
            .rect(rect.x as f64, rect.y as f64, rect.w as f64, rect.h as f64);
        self.ctx.clip();
    }

    fn end_clip(&mut self) {
        self.ctx.restore();
    }
}

// ============================================================================
// Input helpers
// ============================================================================

/// Map a JS mouse button index to a microui [`MouseBtn`].
///
/// Returns `None` for unrecognised buttons.
pub fn map_mouse_button(button: i16) -> Option<MouseBtn> {
    match button {
        0 => Some(MouseBtn::LEFT),
        1 => Some(MouseBtn::MIDDLE),
        2 => Some(MouseBtn::RIGHT),
        _ => None,
    }
}

/// Map a JS `KeyboardEvent.key` value to a microui [`Key`].
///
/// Returns `None` for keys that microui does not track.
pub fn map_keyboard_key(key: &str) -> Option<Key> {
    match key {
        "Shift" => Some(Key::SHIFT),
        "Control" => Some(Key::CTRL),
        "Alt" => Some(Key::ALT),
        "Enter" => Some(Key::RETURN),
        "Backspace" => Some(Key::BACKSPACE),
        _ => None,
    }
}

/// Feed a [`MouseEvent`] into microui as `input_mousemove`.
///
/// Obtain mouse coordinates relative to the target canvas via
/// `event.offset_x()` / `event.offset_y()`.
pub fn handle_mouse_move(ctx: &mut crate::Context, event: &MouseEvent) {
    ctx.input_mousemove(event.offset_x(), event.offset_y());
}

/// Feed a mousedown [`MouseEvent`] into microui.
pub fn handle_mouse_down(ctx: &mut crate::Context, event: &MouseEvent) {
    if let Some(btn) = map_mouse_button(event.button()) {
        ctx.input_mousedown(event.offset_x(), event.offset_y(), btn);
    }
}

/// Feed a mouseup [`MouseEvent`] into microui.
pub fn handle_mouse_up(ctx: &mut crate::Context, event: &MouseEvent) {
    if let Some(btn) = map_mouse_button(event.button()) {
        ctx.input_mouseup(event.offset_x(), event.offset_y(), btn);
    }
}

/// Feed a [`WheelEvent`] into microui as `input_scroll`.
///
/// Interprets the wheel delta according to its [`deltaMode`]:
///
/// | Mode | Meaning   | Conversion                |
/// |------|-----------|---------------------------|
/// | 0    | pixels    | used as-is                |
/// | 1    | lines     | multiplied by line height |
/// | 2    | pages     | ignored (rarely used)     |
///
/// [`deltaMode`]: WheelEvent::delta_mode
pub fn handle_wheel(ctx: &mut crate::Context, event: &WheelEvent) {
    const LINE_HEIGHT: f64 = 20.0;
    let dy = match event.delta_mode() {
        WheelEvent::DOM_DELTA_PIXEL => event.delta_y(),
        WheelEvent::DOM_DELTA_LINE => event.delta_y() * LINE_HEIGHT,
        WheelEvent::DOM_DELTA_PAGE => {
            // Page scrolling is uncommon for UI panels — ignore.
            return;
        }
        _ => event.delta_y(),
    };
    ctx.input_scroll(0, dy as i32);
}

/// Feed a [`KeyboardEvent`] keydown into microui.
pub fn handle_key_down(ctx: &mut crate::Context, event: &KeyboardEvent) {
    if let Some(key) = map_keyboard_key(&event.key()) {
        ctx.input_keydown(key);
    }
}

/// Feed a [`KeyboardEvent`] keyup into microui.
pub fn handle_key_up(ctx: &mut crate::Context, event: &KeyboardEvent) {
    if let Some(key) = map_keyboard_key(&event.key()) {
        ctx.input_keyup(key);
    }
}

/// Feed a [`KeyboardEvent`] keypress into microui as text input.
///
/// Call this from a `keydown` listener to capture printable characters.
/// Keys already handled by [`handle_key_down`] (Shift, Ctrl, Alt, Enter,
/// Backspace) are filtered out so they are not double-processed.
pub fn handle_key_press(ctx: &mut crate::Context, event: &KeyboardEvent) {
    let key = event.key();
    // Skip modifier / control keys — those are handled by handle_key_down.
    if key.len() == 1 {
        // Only pass printable ASCII and space; ignore non-printable characters.
        let ch = key.chars().next().unwrap();
        if ch.is_ascii_graphic() || ch == ' ' {
            ctx.input_text(&key);
        }
    }
}

/// Feed arbitrary text (e.g. from an IME or `beforeinput` event) into microui.
pub fn handle_text_input(ctx: &mut crate::Context, text: &str) {
    ctx.input_text(text);
}

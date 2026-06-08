use crate::backend::RenderingBackend;
use crate::{Color as MuColor, Font as MuFont, FontMetrics, Icon, Key, MouseBtn, Rect, Vec2};
use raylib::prelude::*;

// ============================================================================
// RaylibFontMetrics
// ============================================================================

/// Ready-to-use [`FontMetrics`] implementation backed by raylib's text measurement functions.
#[derive(derive_new::new)]
pub struct RaylibFontMetrics {
    pub font_size: i32,
}

impl FontMetrics for RaylibFontMetrics {
    fn text_width(&self, _font: MuFont, text: &str) -> i32 {
        // raylib's MeasureText expects a null-terminated C string.
        // For short strings we avoid allocation by using a stack buffer.
        let mut buf = [0u8; 256];
        let c_str = if text.len() < 255 {
            buf[..text.len()].copy_from_slice(text.as_bytes());
            buf[text.len()] = 0;
            std::str::from_utf8(&buf[..=text.len()]).unwrap()
        } else {
            // Fallback for long strings — allocate.
            // In practice UI text rarely exceeds 255 bytes.
            let s = std::ffi::CString::new(text).unwrap();
            // SAFETY: we immediately call MeasureText and drop the CString
            unsafe {
                return raylib::ffi::MeasureText(s.as_ptr(), self.font_size);
            }
        };
        unsafe { raylib::ffi::MeasureText(c_str.as_ptr() as *const i8, self.font_size) }
    }

    fn text_height(&self, _font: MuFont) -> i32 {
        self.font_size
    }
}

// ============================================================================
// RaylibBackend
// ============================================================================

/// Raylib rendering backend.
///
/// Wraps a [`RaylibDrawHandle`] and implements [`RenderingBackend`] so you can
/// call [`render`](RenderingBackend::render) to draw the entire microui command list.
///
/// # Example
///
/// ```ignore
/// let mut d = rl.begin_drawing(&thread);
/// let mut backend = RaylibBackend::new(&mut d, 20);
/// backend.render(&ctx);
/// ```
pub struct RaylibBackend<'a, 'b> {
    d: &'b mut RaylibDrawHandle<'a>,
    font_size: i32,
}

impl<'a, 'b> RaylibBackend<'a, 'b> {
    pub fn new(d: &'b mut RaylibDrawHandle<'a>, font_size: i32) -> Self {
        Self { d, font_size }
    }
}

impl RenderingBackend for RaylibBackend<'_, '_> {
    fn draw_rect(&mut self, rect: Rect, color: MuColor) {
        self.d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
    }

    fn draw_text(&mut self, _font: MuFont, text: &str, pos: Vec2, color: MuColor) {
        self.d.draw_text(text, pos.x, pos.y, self.font_size, color);
    }

    fn draw_icon(&mut self, id: Icon, rect: Rect, color: MuColor) {
        let r = rect;
        match id {
            Icon::Close => {
                let pad = 4;
                self.d.draw_line(
                    r.x + pad,
                    r.y + pad,
                    r.x + r.w - pad,
                    r.y + r.h - pad,
                    color,
                );
                self.d.draw_line(
                    r.x + r.w - pad,
                    r.y + pad,
                    r.x + pad,
                    r.y + r.h - pad,
                    color,
                );
            }
            Icon::Check => {
                self.d.draw_line(
                    r.x + 3,
                    r.y + r.h / 2,
                    r.x + r.w / 2,
                    r.y + r.h - 4,
                    color,
                );
                self.d.draw_line(
                    r.x + r.w / 2,
                    r.y + r.h - 4,
                    r.x + r.w - 4,
                    r.y + 4,
                    color,
                );
            }
            Icon::Collapsed => {
                let x = r.x as f32 + 4.0;
                let y = r.y as f32 + 4.0;
                let w = (r.w - 8) as f32;
                let h = (r.h - 8) as f32;
                self.d.draw_triangle(
                    Vector2 { x, y },
                    Vector2 { x, y: y + h, },
                    Vector2 { x: x + w, y: y + h / 2.0 },
                    color,
                );
            }
            Icon::Expanded => {
                let x = r.x as f32 + 4.0;
                let y = r.y as f32 + 4.0;
                let w = (r.w - 8) as f32;
                let h = (r.h - 8) as f32;
                self.d.draw_triangle(
                    Vector2 { x, y },
                    Vector2 { x: x + w, y },
                    Vector2 { x: x + w / 2.0, y: y + h },
                    color,
                );
            }
            Icon::Max => {}
        }
    }

    fn begin_clip(&mut self, rect: Rect) {
        unsafe {
            raylib::ffi::BeginScissorMode(rect.x, rect.y, rect.w, rect.h);
        }
    }

    fn end_clip(&mut self) {
        unsafe {
            raylib::ffi::EndScissorMode();
        }
    }
}

// ============================================================================
// Input helpers
// ============================================================================

/// Map a raylib [`MouseButton`] to a microui [`MouseBtn`].
///
/// Returns `None` for unsupported buttons.
pub fn map_mouse_button(button: MouseButton) -> Option<MouseBtn> {
    match button {
        MouseButton::MOUSE_BUTTON_LEFT => Some(MouseBtn::LEFT),
        MouseButton::MOUSE_BUTTON_RIGHT => Some(MouseBtn::RIGHT),
        MouseButton::MOUSE_BUTTON_MIDDLE => Some(MouseBtn::MIDDLE),
        _ => None,
    }
}

/// Map a raylib [`KeyboardKey`] to a microui [`Key`].
///
/// Returns `None` for keys that microui does not track.
pub fn map_keyboard_key(key: KeyboardKey) -> Option<Key> {
    match key {
        KeyboardKey::KEY_LEFT_SHIFT | KeyboardKey::KEY_RIGHT_SHIFT => Some(Key::SHIFT),
        KeyboardKey::KEY_LEFT_CONTROL | KeyboardKey::KEY_RIGHT_CONTROL => Some(Key::CTRL),
        KeyboardKey::KEY_LEFT_ALT | KeyboardKey::KEY_RIGHT_ALT => Some(Key::ALT),
        KeyboardKey::KEY_ENTER | KeyboardKey::KEY_KP_ENTER => Some(Key::RETURN),
        KeyboardKey::KEY_BACKSPACE => Some(Key::BACKSPACE),
        _ => None,
    }
}

/// Feed all relevant input state from raylib into microui's context.
///
/// Call this once per frame **before** `ctx.begin()`.  It handles mouse
/// position, all three mouse buttons, scroll wheel, modifier / enter /
/// backspace keys, and character input.
pub fn handle_input(rl: &mut RaylibHandle, ctx: &mut crate::Context) {
    let mouse = rl.get_mouse_position();
    let mx = mouse.x as i32;
    let my = mouse.y as i32;
    ctx.input_mousemove(mx, my);

    // Mouse buttons
    for btn in [
        MouseButton::MOUSE_BUTTON_LEFT,
        MouseButton::MOUSE_BUTTON_RIGHT,
        MouseButton::MOUSE_BUTTON_MIDDLE,
    ] {
        if let Some(mb) = map_mouse_button(btn) {
            if rl.is_mouse_button_pressed(btn) {
                ctx.input_mousedown(mx, my, mb);
            }
            if rl.is_mouse_button_released(btn) {
                ctx.input_mouseup(mx, my, mb);
            }
        }
    }

    // Scroll wheel
    let wheel = rl.get_mouse_wheel_move();
    if wheel != 0.0 {
        ctx.input_scroll(0, (wheel * -30.0) as i32);
    }

    // Keyboard
    let key_pairs = [
        KeyboardKey::KEY_LEFT_SHIFT,
        KeyboardKey::KEY_RIGHT_SHIFT,
        KeyboardKey::KEY_LEFT_CONTROL,
        KeyboardKey::KEY_RIGHT_CONTROL,
        KeyboardKey::KEY_LEFT_ALT,
        KeyboardKey::KEY_RIGHT_ALT,
        KeyboardKey::KEY_ENTER,
        KeyboardKey::KEY_KP_ENTER,
        KeyboardKey::KEY_BACKSPACE,
    ];
    for &rk in &key_pairs {
        if let Some(mk) = map_keyboard_key(rk) {
            if rl.is_key_pressed(rk) {
                ctx.input_keydown(mk);
            }
            if rl.is_key_released(rk) {
                ctx.input_keyup(mk);
            }
        }
    }

    // Character input
    while let Some(ch) = rl.get_char_pressed() {
        if ch.is_ascii_graphic() || ch == ' ' {
            ctx.input_text(&ch.to_string());
        }
    }
}

impl From<MuColor> for raylib::ffi::Color {
    fn from(val: MuColor) -> Self {
        raylib::ffi::Color { r: val.r, b: val.b, g: val.g, a: val.a }
    }
}
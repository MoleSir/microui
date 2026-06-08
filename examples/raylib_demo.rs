use microui::{Command, Context, Font as MuFont, FontMetrics, Icon, Key, MouseBtn, Rect, Res};
use raylib::prelude::*;

struct DemoFontMetrics {
    font_size: i32,
}

impl FontMetrics for DemoFontMetrics {
    fn text_width(&self, _font: MuFont, text: &str) -> i32 {
        unsafe {
            raylib::ffi::MeasureText(
                raylib::ffi::TextFormat(text.as_ptr() as *const i8, text.len() as i32),
                self.font_size,
            )
        }
    }

    fn text_height(&self, _font: MuFont) -> i32 {
        self.font_size
    }
}

fn to_rl(c: &microui::Color) -> Color {
    Color { r: c.r, g: c.g, b: c.b, a: c.a }
}

fn draw_icon(d: &mut RaylibDrawHandle, id: Icon, rect: Rect, color: Color) {
    let r = rect;

    match id {
        Icon::Close => {
            let pad = 4;
            d.draw_line(r.x + pad, r.y + pad, r.x + r.w - pad, r.y + r.h - pad, color);
            d.draw_line(r.x + r.w - pad, r.y + pad, r.x + pad, r.y + r.h - pad, color);
        }
        Icon::Check => {
            d.draw_line(r.x + 3, r.y + r.h / 2, r.x + r.w / 2, r.y + r.h - 4, color);
            d.draw_line(r.x + r.w / 2, r.y + r.h - 4, r.x + r.w - 4, r.y + 4, color);
        }
        Icon::Collapsed => {
            let x = r.x as f32 + 4.0;
            let y = r.y as f32 + 4.0;
            let w = (r.w - 8) as f32;
            let h = (r.h - 8) as f32;
            d.draw_triangle(Vector2 { x, y }, Vector2 { x, y: y + h }, Vector2 { x: x + w, y: y + h / 2.0 }, color);
        }
        Icon::Expanded => {
            let x = r.x as f32 + 4.0;
            let y = r.y as f32 + 4.0;
            let w = (r.w - 8) as f32;
            let h = (r.h - 8) as f32;
            d.draw_triangle(Vector2 { x, y }, Vector2 { x: x + w, y }, Vector2 { x: x + w / 2.0, y: y + h, }, color);
        }
        Icon::Max => {}
    }
}

fn render_commands(ctx: &Context, d: &mut RaylibDrawHandle) {
    let mut idx = 0;
    let mut scissor_active = false;

    while let Some(cmd) = ctx.next_command(&mut idx) {
        match cmd {
            Command::Rect { rect, color } => {
                d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, to_rl(color));
            }
            Command::Text {pos, color, text, ..} => {
                d.draw_text(text, pos.x, pos.y, ctx.style.size.y, to_rl(color));
            }
            Command::Icon { rect, id, color } => {
                draw_icon(d, *id, *rect, to_rl(color));
            }
            Command::Clip { rect } => {
                // End previous scissor if any, then begin new one
                if scissor_active {
                    unsafe { raylib::ffi::EndScissorMode() };
                }
                unsafe { raylib::ffi::BeginScissorMode(rect.x, rect.y, rect.w, rect.h) };
                scissor_active = true;
            }
            Command::Jump { .. } => {
                unreachable!("Jump commands are skipped transparently")
            }
        }
    }

    if scissor_active {
        unsafe { raylib::ffi::EndScissorMode() };
    }
}

fn main() {
    let (mut rl, thread) = raylib::init()
        .size(800, 600)
        .title("microui + raylib")
        .build();

    let mut ctx = Context::new(Box::new(DemoFontMetrics { font_size: 20 }));
    while !rl.window_should_close() {

        let mouse = rl.get_mouse_position();
        let mx = mouse.x as i32;
        let my = mouse.y as i32;
        ctx.input_mousemove(mx, my);

        if rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT) {
            ctx.input_mousedown(mx, my, MouseBtn::LEFT);
        }
        if rl.is_mouse_button_released(MouseButton::MOUSE_BUTTON_LEFT) {
            ctx.input_mouseup(mx, my, MouseBtn::LEFT);
        }
        if rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_RIGHT) {
            ctx.input_mousedown(mx, my, MouseBtn::RIGHT);
        }
        if rl.is_mouse_button_released(MouseButton::MOUSE_BUTTON_RIGHT) {
            ctx.input_mouseup(mx, my, MouseBtn::RIGHT);
        }
        if rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_MIDDLE) {
            ctx.input_mousedown(mx, my, MouseBtn::MIDDLE);
        }
        if rl.is_mouse_button_released(MouseButton::MOUSE_BUTTON_MIDDLE) {
            ctx.input_mouseup(mx, my, MouseBtn::MIDDLE);
        }

        let wheel = rl.get_mouse_wheel_move();
        if wheel != 0.0 {
            ctx.input_scroll(0, (wheel * -30.0) as i32);
        }

        // 键盘
        let key_pairs = [
            (KeyboardKey::KEY_LEFT_SHIFT, Key::SHIFT),
            (KeyboardKey::KEY_RIGHT_SHIFT, Key::SHIFT),
            (KeyboardKey::KEY_LEFT_CONTROL, Key::CTRL),
            (KeyboardKey::KEY_RIGHT_CONTROL, Key::CTRL),
            (KeyboardKey::KEY_LEFT_ALT, Key::ALT),
            (KeyboardKey::KEY_RIGHT_ALT, Key::ALT),
            (KeyboardKey::KEY_ENTER, Key::RETURN),
            (KeyboardKey::KEY_KP_ENTER, Key::RETURN),
            (KeyboardKey::KEY_BACKSPACE, Key::BACKSPACE),
        ];
        for (rk, mk) in &key_pairs {
            if rl.is_key_pressed(*rk) {
                ctx.input_keydown(*mk);
            }
            if rl.is_key_released(*rk) {
                ctx.input_keyup(*mk);
            }
        }

        while let Some(ch) = rl.get_char_pressed() {
            if ch.is_ascii_graphic() || ch == ' ' {
                ctx.input_text(&ch.to_string());
            }
        }

        ctx.begin();
        if ctx.begin_window("Demo Window", Rect::new(40, 40, 300, 450)).contains(Res::ACTIVE) {
            ctx.layout_row(2, &[60, -1], 0);

            ctx.label("First:");
            if ctx.button("Button 1").contains(Res::SUBMIT) {
                println!("Pressed button 1");
            }

            ctx.label("Second:");
            if ctx.button("Button 2").contains(Res::SUBMIT) {
                println!("Pressed button 2");
                ctx.open_popup("My popup");
            }

            if ctx.begin_popup("My popup").contains(Res::ACTIVE) {
                ctx.label("Hello world!");
                ctx.end_popup();
            }
        }
        ctx.end_window();
        ctx.end();

        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::DARKGRAY);
        render_commands(&ctx, &mut d);
    }
}

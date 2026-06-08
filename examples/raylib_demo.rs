use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::{Context, Rect, Res};
use raylib::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(1200, 1200)
        .title("microui + raylib")
        .build();

    const FONT_SIZE: i32 = 50;
    let mut hue_value: f32 = 0.0;
    let mut ctx = Context::new(Box::new(RaylibFontMetrics::new(FONT_SIZE)));
    ctx.style.title_height = FONT_SIZE + 8;
    ctx.style.size.y = FONT_SIZE + 8;

    while !rl.window_should_close() {
        // Feed input from raylib into microui
        handle_input(&mut rl, &mut ctx);

        // --- UI definition ---
        ctx.begin();

        if ctx.begin_window("Demo Window", Rect::new(40, 40, 1000, 800))?.contains(Res::ACTIVE) {
            ctx.layout_row(2, &[200, -1], 0)?;

            ctx.label("First:")?;
            if ctx.button("Button 1")?.contains(Res::SUBMIT) {
                println!("Pressed button 1");
            }

            ctx.label("Second:")?;
            if ctx.button("Button 2")?.contains(Res::SUBMIT) {
                println!("Pressed button 2");
                ctx.open_popup("My popup")?;
            }

            if ctx.begin_popup("My popup")?.contains(Res::ACTIVE) {
                ctx.label("Hello world!")?;
                ctx.end_popup()?;
            }
        }
        ctx.end_window()?;

        if ctx.begin_window("Sclice Window", Rect::new(40, 40, 1000, 800))?.contains(Res::ACTIVE) {
            ctx.layout_row(2, &[200, -1], 0)?;

            ctx.label("First:")?;
            ctx.slider(&mut hue_value, 0.0, 360.0)?;
        }
        ctx.end_window()?;

        ctx.end()?;

        // --- Rendering ---
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::color_from_hsv(hue_value, 1.0, 1.0));
        let mut backend = RaylibBackend::new(&mut d, FONT_SIZE);
        backend.render(&ctx);
    }

    Ok(())
}

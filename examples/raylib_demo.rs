use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::App;
use microui::{Rect, Res};
use raylib::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(1200, 1200)
        .title("microui + raylib")
        .build();

    const FONT_SIZE: i32 = 50;
    let mut hue_value: f32 = 0.0;
    let mut app = App::new(Box::new(RaylibFontMetrics::new(FONT_SIZE)));
    app.style.title_height = FONT_SIZE + 8;
    app.style.size.y = FONT_SIZE + 8;

    while !rl.window_should_close() {
        // Feed input from raylib into microui
        handle_input(&mut rl, &mut app.ctx);

        // --- UI definition ---
        app.begin(|ui| {
            ui.window("Demo Window", Rect::new(40, 40, 1000, 800), |ui| {
                ui.layout_rown(&[200, -1], 0)?;

                ui.label("First:")?;
                if ui.button("Button 1")?.contains(Res::SUBMIT) {
                    println!("Pressed button 1");
                }

                ui.label("Second:")?;
                if ui.button("Button 2")?.contains(Res::SUBMIT) {
                    println!("Pressed button 2");
                    ui.open_popup("My popup")?;
                }

                ui.popup("My popup", |ui| {
                    ui.label("Hello world!")?;
                    Ok(())
                })?;

                Ok(())
            })?;

            ui.window("Slider Window", Rect::new(60, 60, 1000, 800), |ui| {
                ui.layout_rown(&[200, -1], 0)?;

                ui.label("Hue:")?;
                ui.slider(&mut hue_value, 0.0, 360.0)?;
                Ok(())
            })?;

            Ok(())
        })?;

        // --- Rendering ---
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::color_from_hsv(hue_value, 1.0, 1.0));
        let mut backend = RaylibBackend::new(&mut d, FONT_SIZE);
        backend.render(&app.ctx);
    }

    Ok(())
}

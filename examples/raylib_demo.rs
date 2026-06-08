use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::{Ui, WithFrame, WithWidget};
use microui::{Rect, Res};
use raylib::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(1200, 1200)
        .title("microui + raylib")
        .build();

    const FONT_SIZE: i32 = 30;
    let mut r: f32 = 0.0;
    let mut g: f32 = 0.0;
    let mut b: f32 = 0.0;
    let mut checks = [true; 3];
    
    let mut ui = Ui::new(Box::new(RaylibFontMetrics::new(FONT_SIZE)));
    ui.style.title_height = FONT_SIZE + 8;
    ui.style.size.y = FONT_SIZE + 8;

    while !rl.window_should_close() {
        // Feed input from raylib into microui
        handle_input(&mut rl, &mut ui.ctx);

        // UI definition 
        ui.begin(|ui| {
            ui.window("Demo Window", Rect::new(40, 40, 1000, 800), |window| {
                if window.header("Test Buttons")?.contains(Res::ACTIVE) {
                    window.row_layout(&[200, -1], 0, |layout| {
                        layout.label("First:")?;
                        layout.button("Button 1")?;
                        layout.label("Second:")?;
                        if layout.button("Button 2")?.contains(Res::SUBMIT) {
                            layout.open_popup("My popup")?;
                        }
        
                        layout.popup("My popup", |layout| {
                            layout.label("Hello world!")?;
                            Ok(())
                        })?;
                        Ok(())
                    })?;
                }

                if window.header("Tree and Text")?.contains(Res::ACTIVE) {
                    window.row_layout(&[500, -1], 0, |layout| {
                        layout.column_layout(|layout| {
                            layout.treenode("Test 1", |tn| {
                                tn.treenode("Test 1a", |tn| {
                                    tn.label("Hello")?;
                                    tn.label("Word")?;
                                    Ok(())
                                })?;
                                tn.treenode("Test 1b", |tn| {
                                    tn.button("Button 1")?;
                                    tn.button("Button 2")?;
                                    Ok(())
                                })?;
                                Ok(())
                            })?;
        
                            layout.treenode("Test 2", |tn| {
                                tn.row_layout(&[250, -1], 0, |layout| {
                                    layout.button("Button 1")?;
                                    layout.button("Button 2")?;
                                    layout.button("Button 3")?;
                                    layout.button("Button 4")?;
                                    Ok(())
                                })?;
                                Ok(())
                            })?;

                            layout.treenode("Test 3", |tn| {
                                tn.checkbox("Checkbox 1", &mut checks[0])?;
                                tn.checkbox("Checkbox 2", &mut checks[1])?;
                                tn.checkbox("Checkbox 3", &mut checks[2])?;
                                Ok(())
                            })?;

                            Ok(())
                        })?;
                        Ok(())
                    })?;

                    window.column_layout(|layout| {
                        layout.label("Lorem ipsum dolor sit amet, consectetur adipiscing")?;
                        Ok(())
                    })?;
                }

                Ok(())
            })?;

            ui.window("Back Color Window", Rect::new(60, 60, 1000, 800), |window| {
                window.row_layout(&[150, -1], 0, |layout| {
                    layout.label("Red:")?;
                    layout.slider(&mut r, 0.0, 256.0)?;

                    layout.label("Green:")?;
                    layout.slider(&mut g, 0.0, 256.0)?;

                    layout.label("Blue:")?;
                    layout.slider(&mut b, 0.0, 256.0)?;
                    Ok(())
                })?;
                Ok(())
            })?;

            Ok(())
        })?;

        // Rendering 
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::new(r as u8, g as u8, b as u8, 255));
        let mut backend = RaylibBackend::new(&mut d, FONT_SIZE);
        backend.render(&ui.ctx);
    }

    Ok(())
}

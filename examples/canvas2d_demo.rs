//! Canvas 2D rendering demo for microui.
//!
//! This example compiles to Wasm and renders the microui UI onto an HTML
//! `<canvas>` element using the Canvas 2D API.
//!
//! # Build & Run
//!
//! ```sh
//! # 1. Build the Wasm binary
//! cargo build --example canvas2d_demo \
//!     --target wasm32-unknown-unknown \
//!     --features canvas2d-backend
//!
//! # 2. Generate JS bindings
//! wasm-bindgen --target web \
//!     target/wasm32-unknown-unknown/debug/examples/canvas2d_demo.wasm \
//!     --out-dir examples/
//!
//! # 3. Serve and open in a browser
//! python3 -m http.server 8000 --directory examples/
//! # → http://localhost:8000/canvas2d_demo.html
//! ```

#![no_main] // wasm_bindgen provides its own entry point

use microui::backend::canvas2d::{CanvasBackend, CanvasFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::{Ui, WithFrame, WithWidget};
use microui::{Key, MouseBtn, Rect, Res};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::*;

// ── App state ─────────────────────────────────────────────────────────────────

/// Per-frame input buffer — accumulates browser events between renders.
struct InputBuffer {
    mouse_x: i32,
    mouse_y: i32,
    mousedown: Vec<MouseBtn>,
    mouseup: Vec<MouseBtn>,
    scroll_dy: i32,
    keydown: Vec<Key>,
    keyup: Vec<Key>,
    text: String,
}

impl InputBuffer {
    fn new() -> Self {
        Self {
            mouse_x: 0,
            mouse_y: 0,
            mousedown: Vec::new(),
            mouseup: Vec::new(),
            scroll_dy: 0,
            keydown: Vec::new(),
            keyup: Vec::new(),
            text: String::new(),
        }
    }

    /// Drain all accumulated events into the microui context.
    /// Call once per frame **before** `ui.begin()`.
    fn feed(&mut self, ctx: &mut microui::Context) {
        ctx.input_mousemove(self.mouse_x, self.mouse_y);

        for btn in self.mousedown.drain(..) {
            ctx.input_mousedown(self.mouse_x, self.mouse_y, btn);
        }
        for btn in self.mouseup.drain(..) {
            ctx.input_mouseup(self.mouse_x, self.mouse_y, btn);
        }

        if self.scroll_dy != 0 {
            ctx.input_scroll(0, self.scroll_dy);
            self.scroll_dy = 0;
        }

        for key in self.keydown.drain(..) {
            ctx.input_keydown(key);
        }
        for key in self.keyup.drain(..) {
            ctx.input_keyup(key);
        }

        if !self.text.is_empty() {
            ctx.input_text(&self.text);
            self.text.clear();
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn window() -> Window {
    web_sys::window().expect("no global `window` object")
}

/// Schedule the next animation frame.
fn request_animation_frame(cb: &Closure<dyn FnMut(f64)>) {
    window()
        .request_animation_frame(cb.as_ref().unchecked_ref())
        .expect("requestAnimationFrame failed");
}

/// Map a JS mouse button index to microui's [`MouseBtn`].
fn map_button(button: i16) -> Option<MouseBtn> {
    match button {
        0 => Some(MouseBtn::LEFT),
        1 => Some(MouseBtn::MIDDLE),
        2 => Some(MouseBtn::RIGHT),
        _ => None,
    }
}

/// Map a JS KeyboardEvent.key to a microui [`Key`] for special keys.
fn map_special_key(key: &str) -> Option<Key> {
    match key {
        "Shift" => Some(Key::SHIFT),
        "Control" => Some(Key::CTRL),
        "Alt" => Some(Key::ALT),
        "Enter" => Some(Key::RETURN),
        "Backspace" => Some(Key::BACKSPACE),
        _ => None,
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[wasm_bindgen(start)]
pub fn main() -> Result<(), JsValue> {
    // -- grab the canvas --
    let document = window().document().expect("no document");
    let canvas = document
        .get_element_by_id("canvas")
        .expect("no <canvas id=\"canvas\"> element in the page");
    let canvas: HtmlCanvasElement = canvas.dyn_into()?;

    // Match the backing store to CSS layout size.
    let w = canvas.client_width().max(800) as u32;
    let h = canvas.client_height().max(600) as u32;
    canvas.set_width(w);
    canvas.set_height(h);

    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .expect("2d context not available")
        .dyn_into()?;

    // -- microui setup --
    const FONT_SIZE: i32 = 16;
    let metrics = CanvasFontMetrics::new(&ctx, FONT_SIZE, "sans-serif");
    let mut ui = Ui::new(Box::new(metrics));
    ui.style.title_height = FONT_SIZE + 8;
    ui.style.size.y = FONT_SIZE + 8;

    // -- input buffer (shared with event listeners) --
    let input = Rc::new(RefCell::new(InputBuffer::new()));

    // -- event listeners ----------------------------------------------------

    // mousemove — track cursor position
    let mousemove_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: MouseEvent| {
            let mut inp = input.borrow_mut();
            inp.mouse_x = event.offset_x();
            inp.mouse_y = event.offset_y();
        }) as Box<dyn FnMut(MouseEvent)>)
    };
    canvas.add_event_listener_with_callback(
        "mousemove",
        mousemove_cb.as_ref().unchecked_ref(),
    )?;

    // mousedown
    let mousedown_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: MouseEvent| {
            if let Some(btn) = map_button(event.button()) {
                let mut inp = input.borrow_mut();
                inp.mouse_x = event.offset_x();
                inp.mouse_y = event.offset_y();
                inp.mousedown.push(btn);
            }
        }) as Box<dyn FnMut(MouseEvent)>)
    };
    canvas.add_event_listener_with_callback(
        "mousedown",
        mousedown_cb.as_ref().unchecked_ref(),
    )?;

    // mouseup (on window so we catch releases outside the canvas)
    let mouseup_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: MouseEvent| {
            if let Some(btn) = map_button(event.button()) {
                let mut inp = input.borrow_mut();
                inp.mouseup.push(btn);
            }
        }) as Box<dyn FnMut(MouseEvent)>)
    };
    window().add_event_listener_with_callback(
        "mouseup",
        mouseup_cb.as_ref().unchecked_ref(),
    )?;

    // wheel — prevent page scroll and accumulate deltas
    let wheel_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: WheelEvent| {
            event.prevent_default();
            let mut inp = input.borrow_mut();
            const LINE_HEIGHT: f64 = 20.0;
            let dy = match event.delta_mode() {
                WheelEvent::DOM_DELTA_PIXEL => event.delta_y(),
                WheelEvent::DOM_DELTA_LINE => event.delta_y() * LINE_HEIGHT,
                WheelEvent::DOM_DELTA_PAGE => return, // ignore page-scroll
                _ => event.delta_y(),
            };
            inp.scroll_dy += dy as i32;
        }) as Box<dyn FnMut(WheelEvent)>)
    };
    canvas.add_event_listener_with_callback("wheel", wheel_cb.as_ref().unchecked_ref())?;

    // keydown
    let keydown_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: KeyboardEvent| {
            let mut inp = input.borrow_mut();
            let key = event.key();
            if let Some(mk) = map_special_key(&key) {
                inp.keydown.push(mk);
            } else if key.chars().count() == 1 {
                // Printable ASCII character — feed as text input.
                if let Some(ch) = key.chars().next() {
                    if ch.is_ascii_graphic() || ch == ' ' {
                        inp.text.push(ch);
                    }
                }
            }
        }) as Box<dyn FnMut(KeyboardEvent)>)
    };
    window().add_event_listener_with_callback(
        "keydown",
        keydown_cb.as_ref().unchecked_ref(),
    )?;

    // keyup
    let keyup_cb = {
        let input = input.clone();
        Closure::wrap(Box::new(move |event: KeyboardEvent| {
            if let Some(mk) = map_special_key(&event.key()) {
                input.borrow_mut().keyup.push(mk);
            }
        }) as Box<dyn FnMut(KeyboardEvent)>)
    };
    window().add_event_listener_with_callback("keyup", keyup_cb.as_ref().unchecked_ref())?;

    // contextmenu — suppress right-click menu inside the canvas
    let ctxmenu_cb = Closure::wrap(Box::new(move |event: MouseEvent| {
        event.prevent_default();
    }) as Box<dyn FnMut(MouseEvent)>);
    canvas.add_event_listener_with_callback(
        "contextmenu",
        ctxmenu_cb.as_ref().unchecked_ref(),
    )?;

    // Leak all event-listener closures — they must live for the page lifetime.
    mousemove_cb.forget();
    mousedown_cb.forget();
    mouseup_cb.forget();
    wheel_cb.forget();
    keydown_cb.forget();
    keyup_cb.forget();
    ctxmenu_cb.forget();

    // -- animation loop ----------------------------------------------------
    //
    // Standard wasm-bindgen pattern for a recursive requestAnimationFrame:
    // store the Closure in an Rc so it can re-schedule itself each frame.

    let animation: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> =
        Rc::new(RefCell::new(None));
    let kickoff = animation.clone();

    // Persistent app state — colours, checkboxes, etc.
    let r = Rc::new(RefCell::new(74.0_f32));
    let g = Rc::new(RefCell::new(74.0_f32));
    let b = Rc::new(RefCell::new(74.0_f32));
    let checks = Rc::new(RefCell::new([false; 3]));

    *kickoff.borrow_mut() = Some(Closure::wrap(Box::new(move |_timestamp: f64| {
        // 1. Drain input events into the context
        input.borrow_mut().feed(&mut ui.ctx);

        // 2. Clear canvas with a mid-grey background
        ctx.set_fill_style_str("#4a4a4a");
        ctx.fill_rect(0.0, 0.0, w as f64, h as f64);

        // 3. Build the UI
        let mut r = r.borrow_mut();
        let mut g = g.borrow_mut();
        let mut b = b.borrow_mut();
        let mut checks = checks.borrow_mut();

        // The closure returns Ok(()) on success; on the first frame no
        // container is open yet, which returns `false`, so we ignore it.
        let _ = ui.begin(|ui| {
            // ── Demo Window ──────────────────────────────────────────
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
                             adipiscing elit. Sed do eiusmod tempor.",
                        )?;
                        Ok(())
                    })?;
                }

                Ok(())
            })?;

            // ── Sliders Window ───────────────────────────────────────
            ui.window("Adjust Color", Rect::new(620, 20, 440, 300), |win| {
                win.row_layout(&[100, -1], 0, |layout| {
                    layout.label("Red:")?;
                    layout.slider(&mut *r, 0.0, 255.0)?;

                    layout.label("Green:")?;
                    layout.slider(&mut *g, 0.0, 255.0)?;

                    layout.label("Blue:")?;
                    layout.slider(&mut *b, 0.0, 255.0)?;

                    Ok(())
                })?;

                // Draw a preview swatch using the current slider values
                win.row_layout(&[100, 40], 0, |layout| {
                    layout.label("Preview:")?;
                    Ok(())
                })?;

                Ok(())
            })?;

            Ok(())
        });

        // 4. Draw a colour-preview rectangle (outside microui command list)
        {
            let rr = *r as u8;
            let gg = *g as u8;
            let bb = *b as u8;
            let color_str = format!("rgb({},{},{})", rr, gg, bb);
            ctx.set_fill_style_str(&color_str);
            // Place it next to the "Preview:" label in the Adjust Color window
            ctx.fill_rect(620.0 + 100.0 + 8.0, 128.0, 36.0, 20.0);
        }

        // 5. Render microui commands
        let mut backend = CanvasBackend::new(&ctx, FONT_SIZE, "sans-serif");
        backend.render(&ui.ctx);

        // 6. Schedule next frame
        request_animation_frame(animation.borrow().as_ref().unwrap());
    }) as Box<dyn FnMut(f64)>));

    // Kick off the loop
    request_animation_frame(kickoff.borrow().as_ref().unwrap());

    Ok(())
}

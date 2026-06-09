# microui

A lightweight, backend-agnostic immediate-mode GUI library for Rust, ported from [rxi/microui](https://github.com/rxi/microui) and redesigned with a Rust-idiomatic callback-based API.



## Features

- Minimal dependencies: the core has only a handful of small, well-audited dependencies.
- Backend-agnostic: define how to draw rectangles, text, and icons via the [`RenderingBackend`] trait, then call `render()` to paint the entire UI.
- Callback-based containers: windows, panels, tree nodes, and popups use closures so `begin`/`end` pairs are always matched.
- Rich widget set — labels, buttons, checkboxes, sliders, textboxes, number inputs, headers, collapsible tree nodes, popups, and flexible row/column layouts.



## Rendering Backends

| Backend | Feature flag | Type | Description |
|---------|-------------|------|-------------|
| [raylib](https://crates.io/crates/raylib) | `raylib-backend` | Native | Windowed app with full mouse/keyboard support. |
| [Canvas 2D](https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API) | `canvas2d-backend` | Wasm | Browser rendering via `<canvas>`. |
| [tiny-skia](https://crates.io/crates/tiny-skia) + [fontdue](https://crates.io/crates/fontdue) | `tiny-skia-backend` | Pure Rust | Off-screen pixel buffer, zero system deps. Export to PNG. |

Implement your own backend by implementing the [`RenderingBackend`] trait (5 methods).



## Quick Start

```toml
[dependencies]
microui = { path = ".", features = ["raylib-backend"] }
```

```rust
use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::{Ui, WithFrame, WithWidget};
use microui::Rect;
use raylib::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(800, 600)
        .title("microui")
        .build();

    let mut ui = Ui::new(Box::new(RaylibFontMetrics::new(20)));

    while !rl.window_should_close() {
        handle_input(&mut rl, &mut ui.ctx);

        ui.begin(|ui| {
            ui.window("Hello", Rect::new(40, 40, 300, 200), |win| {
                win.label("Hello, world!")?;
                if win.button("Click me")?.contains(Res::SUBMIT) {
                    println!("clicked!");
                }
                Ok(())
            })?;
            Ok(())
        })?;

        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::BLACK);
        RaylibBackend::new(&mut d, 20).render(&ui.ctx);
    }

    Ok(())
}
```



## References

- Original C library: [rxi/microui](https://github.com/rxi/microui)

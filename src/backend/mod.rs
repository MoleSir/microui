use crate::core::*;

// ============================================================================
// RenderingBackend trait
// ============================================================================

/// Trait for backends that can render microui command lists.
///
/// Implement the primitive drawing methods for your rendering API, then call
/// [`render`](RenderingBackend::render) to iterate the context's command list
/// and dispatch to your primitives.
pub trait RenderingBackend {
    /// Draw a filled rectangle.
    fn draw_rect(&mut self, rect: Rect, color: Color);

    /// Draw a text string at the given position.
    fn draw_text(&mut self, font: Font, text: &str, pos: Vec2, color: Color);

    /// Draw an icon within the given rectangle.
    fn draw_icon(&mut self, id: Icon, rect: Rect, color: Color);

    /// Begin a clipping region. Subsequent draws are clipped to this rectangle.
    fn begin_clip(&mut self, rect: Rect);

    /// End the current clipping region.
    fn end_clip(&mut self);

    /// Render all commands from the context's command list.
    ///
    /// The default implementation iterates through the command list (transparently
    /// following `Jump` commands) and dispatches to the primitive methods above.
    fn render(&mut self, ctx: &Context) {
        let mut idx = 0;
        let mut clipping = false;

        while let Some(cmd) = ctx.next_command(&mut idx) {
            match cmd {
                Command::Rect { rect, color } => self.draw_rect(*rect, *color),
                Command::Text {
                    font,
                    pos,
                    color,
                    text,
                } => self.draw_text(*font, text, *pos, *color),
                Command::Icon { rect, id, color } => self.draw_icon(*id, *rect, *color),
                Command::Clip { rect } => {
                    if clipping {
                        self.end_clip();
                    }
                    self.begin_clip(*rect);
                    clipping = true;
                }
                Command::Jump { .. } => {
                    // Jump commands are transparently followed by next_command;
                    // they should never appear here.
                    unreachable!("Jump commands are skipped transparently by next_command")
                }
            }
        }

        if clipping {
            self.end_clip();
        }
    }
}

// ============================================================================
// Backend modules (feature-gated)
// ============================================================================

#[cfg(feature = "raylib-backend")]
pub mod raylib;

#[cfg(feature = "canvas2d-backend")]
pub mod canvas2d;

#[cfg(feature = "tiny-skia-backend")]
pub mod tiny_skia;

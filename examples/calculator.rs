use microui::backend::raylib::{handle_input, RaylibBackend, RaylibFontMetrics};
use microui::backend::RenderingBackend;
use microui::ui::{Ui, WithFrame, WithWidget};
use microui::{Rect, Res};
use raylib::prelude::*;

/// A simple recursive-descent parser for `+`, `-`, `*`, `/`, parentheses,
/// unary minus, and decimal numbers.  Returns `f64` or a human-readable error.
fn eval(expr: &str) -> Result<f64, String> {
    // Strip whitespace.
    let filtered: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    if filtered.is_empty() {
        return Ok(0.0);
    }
    let chars: Vec<char> = filtered.chars().collect();
    let mut pos = 0usize;
    let result = parse_expr(&chars, &mut pos)?;
    // Trailing garbage is an error.
    if pos < chars.len() {
        return Err(format!("unexpected '{}' at position {}", chars[pos], pos));
    }
    Ok(result)
}

fn parse_expr(chars: &[char], pos: &mut usize) -> Result<f64, String> {
    let mut lhs = parse_term(chars, pos)?;
    while *pos < chars.len() {
        match chars[*pos] {
            '+' => {
                *pos += 1;
                lhs += parse_term(chars, pos)?;
            }
            '-' => {
                *pos += 1;
                lhs -= parse_term(chars, pos)?;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_term(chars: &[char], pos: &mut usize) -> Result<f64, String> {
    let mut lhs = parse_factor(chars, pos)?;
    while *pos < chars.len() {
        match chars[*pos] {
            '*' => {
                *pos += 1;
                lhs *= parse_factor(chars, pos)?;
            }
            '/' => {
                *pos += 1;
                let rhs = parse_factor(chars, pos)?;
                if rhs == 0.0 {
                    return Err("division by zero".into());
                }
                lhs /= rhs;
            }
            _ => break,
        }
    }
    Ok(lhs)
}

fn parse_factor(chars: &[char], pos: &mut usize) -> Result<f64, String> {
    if *pos >= chars.len() {
        return Err("unexpected end of expression".into());
    }

    // Unary minus / plus.
    if chars[*pos] == '-' {
        *pos += 1;
        return Ok(-parse_factor(chars, pos)?);
    }
    if chars[*pos] == '+' {
        *pos += 1;
        return parse_factor(chars, pos);
    }

    // Parenthesized sub-expression.
    if chars[*pos] == '(' {
        *pos += 1;
        let val = parse_expr(chars, pos)?;
        if *pos < chars.len() && chars[*pos] == ')' {
            *pos += 1;
        } else {
            return Err("missing closing ')'".into());
        }
        return Ok(val);
    }

    // Numeric literal.
    let start = *pos;
    let mut saw_dot = false;
    while *pos < chars.len() {
        let c = chars[*pos];
        if c.is_ascii_digit() {
            *pos += 1;
        } else if c == '.' && !saw_dot {
            saw_dot = true;
            *pos += 1;
        } else {
            break;
        }
    }
    if start == *pos {
        return Err(format!("unexpected '{}'", chars[*pos]));
    }
    let num: String = chars[start..*pos].iter().collect();
    num.parse::<f64>()
        .map_err(|_| format!("invalid number '{}'", num))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut rl, thread) = raylib::init()
        .size(1000, 1000)
        .title("Calculator")
        .build();

    const FONT_SIZE: i32 = 60;
    const BUTTON_WIDTH: i32 = 150;
    const BUTTON_SPACING: i32 = 10;
    let mut ui = Ui::new(Box::new(RaylibFontMetrics::new(FONT_SIZE)));
    ui.style.title_height = FONT_SIZE + 8;
    ui.style.size.y = FONT_SIZE + 8;
    ui.style.spacing = BUTTON_SPACING;
    ui.style.padding = BUTTON_SPACING;

    let mut expression = String::new();

    while !rl.window_should_close() {
        // Feed raylib input (mouse, keyboard) into microui.
        handle_input(&mut rl, &mut ui.ctx);

        // ── Build the calculator UI ────────────────────────────────────────
        ui.begin(|ui| {
            ui.window("Calculator", Rect::new(40, 40, BUTTON_WIDTH * 4 + 5 * BUTTON_SPACING, 800), |win| {
                // -- Display (editable textbox + evaluate on Enter) --
                win.row_layout(&[-1], FONT_SIZE + 20, |layout| {
                    let res = layout.textbox(&mut expression)?;
                    if res.contains(Res::SUBMIT) {
                        match eval(&expression) {
                            Ok(v) => expression = format!("{}", v),
                            Err(e) => expression = e,
                        }
                    }
                    Ok(())
                })?;

                // Small gap between display and buttons.
                win.label("")?;

                // -- Button grid: 5 rows × 4 columns --
                const BTNS: [[&str; 4]; 5] = [
                    ["C", "(", ")", "/"],
                    ["7", "8", "9", "*"],
                    ["4", "5", "6", "-"],
                    ["1", "2", "3", "+"],
                    ["0", ".", "±", "="],
                ];

                for row in &BTNS {
                    win.row_layout(&[BUTTON_WIDTH, BUTTON_WIDTH, BUTTON_WIDTH, BUTTON_WIDTH], FONT_SIZE + 16, |layout| {
                        for &label in row.iter() {
                            if layout.button(label)?.contains(Res::SUBMIT) {
                                match label {
                                    "C" => expression.clear(),
                                    "=" => match eval(&expression) {
                                        Ok(v) => expression = format!("{}", v),
                                        Err(e) => expression = e,
                                    },
                                    "±" => {
                                        // Toggle a leading minus sign.
                                        if expression.starts_with('-') {
                                            expression.remove(0);
                                        } else {
                                            expression.insert(0, '-');
                                        }
                                    }
                                    _ => expression.push_str(label),
                                }
                            }
                        }
                        Ok(())
                    })?;
                }

                Ok(())
            })?;
            Ok(())
        })?;

        // ── Render ────────────────────────────────────────────────────────
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::BLACK);
        let mut backend = RaylibBackend::new(&mut d, FONT_SIZE);
        backend.render(&ui.ctx);
    }

    Ok(())
}

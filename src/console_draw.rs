//! Draws the console over the top half of the window.

use rogue_reborn::prompt::{MARK, Prompt};
use rogue_reborn::ui::font::Font;
use rogue_reborn::ui::{Canvas, Color, FontId, Rect, Ui};
use crate::ui_gl::{self, UiGl};

const BACK: Color = [0.0, 0.0, 0.0, 0.8];
const EDGE: Color = [0.5, 0.5, 0.5, 1.0];
const OUTPUT: Color = [0.8, 0.8, 0.8, 1.0];
const TYPED: Color = [1.0, 1.0, 1.0, 1.0];
const PAD: f32 = 4.0;

pub fn draw_console(prompt: &Prompt, ui: &Ui, ui_gl: &UiGl, framebuffer: [i32; 2]) {
    // A minimized window has no pixels
    if framebuffer[0] <= 0 || framebuffer[1] <= 0 {
        return;
    }
    // The canvas is 4:3 and centered, so the window's edges are outside it
    let canvas = Canvas::fit([framebuffer[0] as f32, framebuffer[1] as f32]);
    let left = -canvas.offset[0] / canvas.scale;
    let top = -canvas.offset[1] / canvas.scale;
    let width = framebuffer[0] as f32 / canvas.scale;
    let height = framebuffer[1] as f32 / canvas.scale / 2.0;
    let font = &ui.text;
    let row = font.height() + 1.0;
    let x = left + PAD;
    let room = width - 2.0 * PAD;

    ui_gl::begin(framebuffer);
    ui_gl::fill(Rect::new(left, top, width, height), BACK);
    ui_gl::fill(Rect::new(left, top + height, width, 1.0), EDGE);

    // The typed line scrolls sideways to keep the cursor in view
    let line = prompt.line();
    let cursor = prompt.cursor();
    let typing_room = room - font.width(MARK) - font.width("_");
    let mut start = 0;
    while start < cursor && font.width(&line[start..cursor]) > typing_room {
        start += line[start..].chars().next().map_or(0, char::len_utf8);
    }
    let y = top + height - row - PAD;
    let text_x = x + font.width(MARK) + font.kerning as f32;
    ui_gl.write(ui, FontId::Text, MARK, [x, y], TYPED);
    ui_gl.write(ui, FontId::Text, &line[start..], [text_x, y], TYPED);
    let before = if start == cursor { 0.0 } else { font.width(&line[start..cursor]) + font.kerning as f32 };
    ui_gl.write(ui, FontId::Text, "_", [text_x + before, y], TYPED);

    // The output fills the rows above, newest at the bottom. A scrolled view shows a row of
    // carets in place of its newest line. A line too wide for the window takes more rows.
    let mut bottom = y - row;
    if prompt.scrolled() {
        ui_gl.write(ui, FontId::Text, "^   ^   ^   ^   ^   ^   ^   ^", [x, bottom], OUTPUT);
        bottom -= row;
    }
    for text in prompt.output() {
        if bottom < top {
            break;
        }
        let mut rows = 0;
        wrap(font, text, room, |_| rows += 1);
        let mut y = bottom - (rows - 1) as f32 * row;
        wrap(font, text, room, |part| {
            ui_gl.write(ui, FontId::Text, part, [x, y], OUTPUT);
            y += row;
        });
        bottom -= rows as f32 * row;
    }
    ui_gl::end();
}

// Splits text into rows no wider than room, at a space where there is one. A row has at least
// one character, so a narrow window cannot stop it.
fn wrap(font: &Font, mut text: &str, room: f32, mut each: impl FnMut(&str)) {
    let kerning = font.kerning as f32;
    loop {
        let (mut width, mut end, mut space) = (-kerning, 0, None);
        for (i, ch) in text.char_indices() {
            width += font.width(ch.encode_utf8(&mut [0; 4])) + kerning;
            if width > room && i > 0 {
                break;
            }
            end = i + ch.len_utf8();
            if ch == ' ' && i > 0 {
                space = Some(i);
            }
        }
        if end == text.len() {
            return each(text);
        }
        let (part, rest) = match space {
            Some(i) => (&text[..i], &text[i + 1..]),
            None => text.split_at(end),
        };
        each(part);
        text = rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str, room: f32) -> Vec<String> {
        // Each glyph of the dot font is 8 wide
        let font = Font::dots(10);
        let mut rows = Vec::new();
        wrap(&font, text, room, |part| rows.push(part.to_string()));
        rows
    }

    #[test]
    fn long_lines_wrap_at_a_space_or_else_anywhere() {
        assert_eq!(rows("bind K", 80.0), ["bind K"]);
        assert_eq!(rows("bind K \"toggle r_sky\"", 80.0), ["bind K", "\"toggle", "r_sky\""]);
        assert_eq!(rows("abcdefghijkl", 40.0), ["abcde", "fghij", "kl"]);
        assert_eq!(rows("abc", 1.0), ["a", "b", "c"]);
        assert_eq!(rows("", 1.0), [""]);
    }
}

//! The console's screen: the line being typed, the lines typed before, and the output.

use std::collections::VecDeque;

use crate::binds::Input;

const OUTPUT_LINES: usize = 512;
const HISTORY_LINES: usize = 64;
const LINE_LENGTH: usize = 256;
const PAGE: i32 = 8;

// Comes before the typed line, and before each submitted line in the output
pub const MARK: &str = "] ";

#[derive(Default)]
pub struct Prompt {
    open: bool,
    line: String,
    // A byte offset into line
    cursor: usize,
    history: VecDeque<String>,
    // The history line shown, while Up and Down move through it
    recall: Option<usize>,
    output: VecDeque<String>,
    // How many lines back from the newest the output is scrolled
    scroll: usize,
    // Set when the console key is pressed. The character it types comes next and is dropped.
    skip_char: bool,
    // Wheel turns not yet a whole line of scrolling
    wheel: f32,
}

impl Prompt {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.skip_char = true;
    }

    // Drops the next typed character. A held console key types one with each repeat.
    pub fn skip_char(&mut self) {
        self.skip_char = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    // Returns whether a typed character should be dropped. Only the first character after the
    // console key is dropped, and only if no other key was pressed in between.
    pub fn skips_char(&mut self) -> bool {
        std::mem::take(&mut self.skip_char)
    }

    pub fn other_key(&mut self) {
        self.skip_char = false;
    }

    pub fn typed(&mut self, ch: char) {
        if matches!(ch, ' '..='~' | '\u{a0}'..='\u{ff}') && self.line.chars().count() < LINE_LENGTH {
            self.line.insert(self.cursor, ch);
            self.cursor += ch.len_utf8();
        }
    }

    // Edits the line or scrolls the output. Returns the line when Enter submits one.
    pub fn key(&mut self, input: Input) -> Option<String> {
        match input {
            Input::Enter | Input::KpEnter => return self.submit(),
            Input::Backspace => {
                if let Some(ch) = self.line[..self.cursor].chars().next_back() {
                    self.cursor -= ch.len_utf8();
                    self.line.remove(self.cursor);
                }
            }
            Input::Delete if self.cursor < self.line.len() => {
                self.line.remove(self.cursor);
            }
            Input::LeftArrow => self.cursor -= self.line[..self.cursor].chars().next_back().map_or(0, char::len_utf8),
            Input::RightArrow => self.cursor += self.line[self.cursor..].chars().next().map_or(0, char::len_utf8),
            Input::Home => self.cursor = 0,
            Input::End => self.cursor = self.line.len(),
            Input::UpArrow => self.recall(match self.recall {
                None => self.history.len().checked_sub(1),
                Some(i) => Some(i.saturating_sub(1)),
            }),
            Input::DownArrow if self.recall.is_some() => self.recall(self.recall.map(|i| i + 1).filter(|&i| i < self.history.len())),
            Input::PageUp => self.scroll(PAGE),
            Input::PageDown => self.scroll(-PAGE),
            _ => {}
        }
        None
    }

    fn submit(&mut self) -> Option<String> {
        self.recall = None;
        self.cursor = 0;
        let line = std::mem::take(&mut self.line);
        if line.trim().is_empty() {
            return None;
        }
        if self.history.back() != Some(&line) {
            if self.history.len() == HISTORY_LINES {
                self.history.pop_front();
            }
            self.history.push_back(line.clone());
        }
        Some(line)
    }

    // Shows a history line, or an empty line past the newest
    fn recall(&mut self, which: Option<usize>) {
        if self.history.is_empty() {
            return;
        }
        self.recall = which;
        match which {
            Some(i) => self.line.clone_from(&self.history[i]),
            None => self.line.clear(),
        }
        self.cursor = self.line.len();
    }

    // Scrolls back by that many lines, or on if it is negative
    pub fn scroll(&mut self, by: i32) {
        let most = self.output.len().saturating_sub(1);
        self.scroll = self.scroll.saturating_add_signed(by as isize).min(most);
    }

    // Scrolls three lines a wheel step. Small steps add up.
    pub fn wheel(&mut self, y: f32) {
        self.wheel += y * 3.0;
        let lines = self.wheel.trunc();
        self.wheel -= lines;
        self.scroll(lines as i32);
    }

    pub fn print(&mut self, line: String) {
        if self.output.len() == OUTPUT_LINES {
            self.output.pop_front();
        }
        self.output.push_back(line);
        // A scrolled view stays on the same lines
        if self.scroll > 0 {
            self.scroll = (self.scroll + 1).min(self.output.len() - 1);
        }
    }

    pub fn line(&self) -> &str {
        &self.line
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn scrolled(&self) -> bool {
        self.scroll > 0
    }

    // The output from the newest line back, starting where it is scrolled to
    pub fn output(&self) -> impl Iterator<Item = &str> {
        self.output.iter().rev().skip(self.scroll).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(p: &mut Prompt, text: &str) {
        text.chars().for_each(|ch| p.typed(ch));
    }

    #[test]
    fn the_line_is_edited_at_the_cursor() {
        let mut p = Prompt::default();
        typed(&mut p, "bnd K");
        for _ in 0..4 {
            p.key(Input::LeftArrow);
        }
        typed(&mut p, "i");
        assert_eq!((p.line(), p.cursor()), ("bind K", 2));
        p.key(Input::End);
        p.key(Input::Backspace);
        typed(&mut p, "é");
        p.key(Input::LeftArrow);
        assert_eq!((p.line(), p.cursor()), ("bind é", 5));
        p.key(Input::Delete);
        p.key(Input::Home);
        p.key(Input::Delete);
        assert_eq!((p.line(), p.cursor()), ("ind ", 0));
        p.key(Input::LeftArrow);
        p.key(Input::Backspace);
        assert_eq!(p.line(), "ind ");
    }

    #[test]
    fn only_printable_characters_are_typed_up_to_the_length() {
        let mut p = Prompt::default();
        typed(&mut p, "a\tb\u{100}c");
        assert_eq!(p.line(), "abc");
        typed(&mut p, &"x".repeat(LINE_LENGTH));
        assert_eq!(p.line().len(), LINE_LENGTH);
    }

    #[test]
    fn enter_submits_the_line_and_keeps_it_in_the_history() {
        let mut p = Prompt::default();
        assert_eq!(p.key(Input::Enter), None);
        typed(&mut p, "bindlist");
        assert_eq!(p.key(Input::Enter).as_deref(), Some("bindlist"));
        assert_eq!(p.line(), "");
        typed(&mut p, "bindlist");
        p.key(Input::KpEnter);
        typed(&mut p, "help");
        p.key(Input::Enter);
        assert_eq!(p.history, ["bindlist", "help"]);
        typed(&mut p, "  ");
        assert_eq!(p.key(Input::Enter), None);
    }

    #[test]
    fn up_and_down_move_through_the_history() {
        let mut p = Prompt::default();
        p.key(Input::UpArrow);
        assert_eq!(p.line(), "");
        for line in ["one", "two", "three"] {
            typed(&mut p, line);
            p.key(Input::Enter);
        }
        p.key(Input::UpArrow);
        assert_eq!((p.line(), p.cursor()), ("three", 5));
        p.key(Input::UpArrow);
        p.key(Input::UpArrow);
        p.key(Input::UpArrow);
        assert_eq!(p.line(), "one");
        p.key(Input::DownArrow);
        assert_eq!(p.line(), "two");
        p.key(Input::DownArrow);
        p.key(Input::DownArrow);
        assert_eq!(p.line(), "");
        p.key(Input::DownArrow);
        assert_eq!(p.line(), "");
        // Down keeps a new line that is not from the history
        typed(&mut p, "draft");
        p.key(Input::DownArrow);
        assert_eq!(p.line(), "draft");
    }

    #[test]
    fn the_history_and_output_keep_only_their_newest_lines() {
        let mut p = Prompt::default();
        for i in 0..HISTORY_LINES + 1 {
            typed(&mut p, &i.to_string());
            p.key(Input::Enter);
        }
        assert_eq!(p.history.len(), HISTORY_LINES);
        assert_eq!(p.history[0], "1");
        for i in 0..OUTPUT_LINES + 1 {
            p.print(i.to_string());
        }
        assert_eq!(p.output().count(), OUTPUT_LINES);
        assert_eq!(p.output().last(), Some("1"));
    }

    #[test]
    fn a_scrolled_view_stays_on_its_lines() {
        let mut p = Prompt::default();
        for i in 0..20 {
            p.print(i.to_string());
        }
        p.key(Input::PageUp);
        assert_eq!(p.output().next(), Some("11"));
        p.print("20".to_string());
        assert_eq!(p.output().next(), Some("11"));
        p.scroll(100);
        assert_eq!(p.output().collect::<Vec<_>>(), ["0"]);
        p.key(Input::PageDown);
        p.scroll(-100);
        assert!(!p.scrolled());
        assert_eq!(p.output().next(), Some("20"));
        for _ in 0..4 {
            p.wheel(0.25);
        }
        assert_eq!(p.output().next(), Some("17"));
    }

    #[test]
    fn the_character_the_console_key_types_is_dropped() {
        let mut p = Prompt::default();
        p.toggle();
        assert!(p.is_open());
        assert!(p.skips_char());
        assert!(!p.skips_char());
        p.toggle();
        p.other_key();
        assert!(!p.skips_char());
        assert!(!p.is_open());
    }
}

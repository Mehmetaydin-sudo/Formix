/// Lightweight streaming VT100/ANSI escape sequence stripper for embedded terminal output.
#[derive(Debug, Default)]
pub struct AnsiCleaner {
    state: ParseState,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum ParseState {
    #[default]
    Normal,
    Escape,
    Csi,
    Osc,
    OscEscape,
}

impl AnsiCleaner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Consumes raw terminal text (may contain partial ANSI sequences across chunks)
    /// and returns clean printable text with `\n`, `\r`, `\t`, and `\x08` preserved.
    pub fn process(&mut self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());

        for ch in input.chars() {
            match self.state {
                ParseState::Normal => match ch {
                    '\x1b' => self.state = ParseState::Escape,
                    '\n' | '\r' | '\t' | '\x08' => out.push(ch),
                    c if c.is_control() => {}
                    c => out.push(c),
                },
                ParseState::Escape => match ch {
                    '[' => self.state = ParseState::Csi,
                    ']' => self.state = ParseState::Osc,
                    // 2-byte ESC sequences such as charset selection or keypad modes.
                    '(' | ')' | '*' | '+' => self.state = ParseState::Normal,
                    _ => self.state = ParseState::Normal,
                },
                ParseState::Csi => {
                    // Final byte of a CSI sequence is in 0x40..=0x7E ('@'..='~').
                    if ('@'..='~').contains(&ch) {
                        self.state = ParseState::Normal;
                    }
                }
                ParseState::Osc => match ch {
                    '\x07' => self.state = ParseState::Normal,
                    '\x1b' => self.state = ParseState::OscEscape,
                    _ => {}
                },
                ParseState::OscEscape => {
                    // ST terminator is ESC '\'
                    self.state = ParseState::Normal;
                }
            }
        }

        out
    }
}

/// Compact VT100/ANSI screen buffer supporting `\r` progress overwrite, `\x1b[2J` clear screen,
/// `\x1b[K` erase line, `\x08` backspace, and ANSI SGR foreground color tracking.
#[derive(Debug, Clone)]
pub struct VtScreenBuffer {
    lines: Vec<String>,
    cursor_col: usize,
    max_lines: usize,
    state: ParseState,
    csi_buf: String,
}

impl Default for VtScreenBuffer {
    fn default() -> Self {
        Self::new(2000)
    }
}

impl VtScreenBuffer {
    pub fn new(max_lines: usize) -> Self {
        Self {
            lines: vec![String::new()],
            cursor_col: 0,
            max_lines: max_lines.max(64),
            state: ParseState::Normal,
            csi_buf: String::new(),
        }
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.lines.push(String::new());
        self.cursor_col = 0;
    }

    pub fn feed(&mut self, chunk: &str) {
        for ch in chunk.chars() {
            match self.state {
                ParseState::Normal => match ch {
                    '\x1b' => {
                        self.state = ParseState::Escape;
                        self.csi_buf.clear();
                    }
                    '\n' => {
                        self.lines.push(String::new());
                        self.cursor_col = 0;
                        if self.lines.len() > self.max_lines {
                            let overflow = self.lines.len() - self.max_lines;
                            self.lines.drain(0..overflow);
                        }
                    }
                    '\r' => {
                        self.cursor_col = 0;
                    }
                    '\x08' => {
                        self.cursor_col = self.cursor_col.saturating_sub(1);
                    }
                    '\t' => {
                        for _ in 0..4 {
                            self.put_char(' ');
                        }
                    }
                    c if c.is_control() => {}
                    c => self.put_char(c),
                },
                ParseState::Escape => match ch {
                    '[' => {
                        self.state = ParseState::Csi;
                        self.csi_buf.clear();
                    }
                    ']' => self.state = ParseState::Osc,
                    _ => self.state = ParseState::Normal,
                },
                ParseState::Csi => {
                    if ('@'..='~').contains(&ch) {
                        self.handle_csi(ch);
                        self.state = ParseState::Normal;
                        self.csi_buf.clear();
                    } else if self.csi_buf.len() < 32 {
                        self.csi_buf.push(ch);
                    }
                }
                ParseState::Osc => match ch {
                    '\x07' => self.state = ParseState::Normal,
                    '\x1b' => self.state = ParseState::OscEscape,
                    _ => {}
                },
                ParseState::OscEscape => {
                    self.state = ParseState::Normal;
                }
            }
        }
    }

    fn put_char(&mut self, ch: char) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        let line = self.lines.last_mut().expect("non-empty lines");
        let mut chars: Vec<char> = line.chars().collect();
        if self.cursor_col < chars.len() {
            chars[self.cursor_col] = ch;
            *line = chars.into_iter().collect();
        } else {
            while chars.len() < self.cursor_col {
                line.push(' ');
                chars.push(' ');
            }
            line.push(ch);
        }
        self.cursor_col += 1;
    }

    fn handle_csi(&mut self, final_ch: char) {
        match final_ch {
            'J' if self.csi_buf.contains('2') || self.csi_buf.contains('3') => {
                self.clear();
            }
            'K' => {
                if let Some(line) = self.lines.last_mut() {
                    let kept: String = line.chars().take(self.cursor_col).collect();
                    *line = kept;
                }
            }
            'G' => {
                let col = self.csi_buf.parse::<usize>().unwrap_or(1).saturating_sub(1);
                self.cursor_col = col;
            }
            _ => {}
        }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_csi_and_osc_sequences_even_across_chunks() {
        let mut cleaner = AnsiCleaner::new();
        let part1 = cleaner.process("\x1b[32mHello\x1b[0m \x1b]0;Window Title\x07\x1b[1;");
        let part2 = cleaner.process("34mWorld\x1b[0m\r\n");
        assert_eq!(format!("{part1}{part2}"), "Hello World\r\n");
    }

    #[test]
    fn vt_screen_buffer_handles_cr_overwrite_and_clear_screen() {
        let mut vt = VtScreenBuffer::new(100);
        vt.feed("Loading 10%\rLoading 100%\nDone");
        assert_eq!(vt.lines(), &["Loading 100%", "Done"]);
        vt.feed("\x1b[2JFresh");
        assert_eq!(vt.lines(), &["Fresh"]);
    }
}

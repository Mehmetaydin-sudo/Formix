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
}

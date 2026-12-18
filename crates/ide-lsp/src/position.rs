use serde::{Deserialize, Serialize};

/// 0-based line and UTF-16 code-unit character offset as mandated by the LSP specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LspPosition {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LspRange {
    pub start: LspPosition,
    pub end: LspPosition,
}

/// Converts a UTF-8 byte offset inside `text` to an LSP 0-based `(line, utf16_col)` position.
pub fn utf8_to_lsp_position(text: &str, byte_offset: usize) -> LspPosition {
    let mut clamped = byte_offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }

    let mut line: u32 = 0;
    let mut utf16_col: u32 = 0;

    for ch in text[..clamped].chars() {
        if ch == '\n' {
            line = line.saturating_add(1);
            utf16_col = 0;
        } else if ch != '\r' {
            utf16_col = utf16_col.saturating_add(ch.len_utf16() as u32);
        }
    }

    LspPosition {
        line,
        character: utf16_col,
    }
}

/// Converts an LSP 0-based `(line, utf16_col)` position to a UTF-8 byte offset inside `text`.
pub fn lsp_to_utf8_offset(text: &str, pos: LspPosition) -> usize {
    let mut current_line: u32 = 0;
    let mut line_start_byte: usize = 0;

    if pos.line > 0 {
        let mut found = false;
        for (idx, ch) in text.char_indices() {
            if ch == '\n' {
                current_line = current_line.saturating_add(1);
                if current_line == pos.line {
                    line_start_byte = idx + 1;
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return text.len();
        }
    }

    let mut utf16_accum: u32 = 0;
    let mut byte_offset = line_start_byte;

    for (rel_idx, ch) in text[line_start_byte..].char_indices() {
        if ch == '\n' || ch == '\r' {
            return line_start_byte + rel_idx;
        }
        if utf16_accum >= pos.character {
            return line_start_byte + rel_idx;
        }
        utf16_accum = utf16_accum.saturating_add(ch.len_utf16() as u32);
        byte_offset = line_start_byte + rel_idx + ch.len_utf8();
    }

    byte_offset
}

/// Converts a Unicode scalar (char) index into a UTF-8 byte offset, clamped to `text.len()`.
pub fn char_index_to_utf8_offset(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(text.len())
}

/// Converts a UTF-8 byte offset into a Unicode scalar (char) index.
pub fn utf8_offset_to_char_index(text: &str, byte_offset: usize) -> usize {
    let mut clamped = byte_offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    text[..clamped].chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_turkish_multibyte_and_emoji_positions() {
        // Line 0: "çğıöşü İ" (all 2-byte UTF-8, 1 UTF-16 unit each)
        // Line 1: "🚀merhaba" ('🚀' is 4 UTF-8 bytes, 2 UTF-16 units)
        let text = "çğıöşü İ\n🚀merhaba\nson";

        // Position of 'İ' on line 0: 7 chars before it ("çğıöşü ")
        let i_byte = text.find('İ').expect("find İ");
        let pos = utf8_to_lsp_position(text, i_byte);
        assert_eq!(
            pos,
            LspPosition {
                line: 0,
                character: 7
            }
        );
        assert_eq!(lsp_to_utf8_offset(text, pos), i_byte);

        // Position of 'm' after '🚀' on line 1: UTF-16 column is 2 (surrogate pair)
        let m_byte = text.find("merhaba").expect("find merhaba");
        let m_pos = utf8_to_lsp_position(text, m_byte);
        assert_eq!(
            m_pos,
            LspPosition {
                line: 1,
                character: 2
            }
        );
        assert_eq!(lsp_to_utf8_offset(text, m_pos), m_byte);

        // Position of 'n' in "son" on line 2
        let n_byte = text.len() - 1;
        let n_pos = utf8_to_lsp_position(text, n_byte);
        assert_eq!(
            n_pos,
            LspPosition {
                line: 2,
                character: 2
            }
        );
        assert_eq!(lsp_to_utf8_offset(text, n_pos), n_byte);
    }

    #[test]
    fn clamps_out_of_bounds_lsp_positions_gracefully() {
        let text = "satır1\nsatır2";
        assert_eq!(
            lsp_to_utf8_offset(
                text,
                LspPosition {
                    line: 0,
                    character: 999
                }
            ),
            "satır1".len()
        );
        assert_eq!(
            lsp_to_utf8_offset(
                text,
                LspPosition {
                    line: 99,
                    character: 0
                }
            ),
            text.len()
        );
    }
}

use crate::error::EditorError;
use ropey::Rope;
use std::collections::VecDeque;

const DEFAULT_MAX_HISTORY: usize = 200;

/// Byte-and-point edit description used to drive incremental `tree-sitter` reparsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEditDelta {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub start_row: usize,
    pub start_col: usize,
    pub old_end_row: usize,
    pub old_end_col: usize,
    pub new_end_row: usize,
    pub new_end_col: usize,
}

/// High-performance `ropey`-backed text buffer with O(1) structural-sharing undo/redo.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    rope: Rope,
    undo_stack: VecDeque<Rope>,
    redo_stack: Vec<Rope>,
    max_history: usize,
    revision: u64,
    saved_revision: u64,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl TextBuffer {
    pub fn new() -> Self {
        Self::from_str("")
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
            revision: 0,
            saved_revision: 0,
        }
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    pub fn len_lines(&self) -> usize {
        self.rope.len_lines().max(1)
    }

    pub fn line(&self, line_idx: usize) -> Option<String> {
        if line_idx < self.rope.len_lines() {
            Some(self.rope.line(line_idx).to_string())
        } else {
            None
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.pop_front();
        }
        // `Rope::clone` is O(1) due to Arc-based structural sharing.
        self.undo_stack.push_back(self.rope.clone());
        self.redo_stack.clear();
    }

    pub fn insert_at(
        &mut self,
        char_idx: usize,
        text: &str,
    ) -> Result<Option<TextEditDelta>, EditorError> {
        let len = self.rope.len_chars();
        if char_idx > len {
            return Err(EditorError::CharIndexOutOfBounds {
                index: char_idx,
                len,
            });
        }
        if text.is_empty() {
            return Ok(None);
        }
        let start_byte = self.rope.char_to_byte(char_idx);
        let (start_row, start_col) = byte_to_row_col(&self.rope, start_byte);

        self.push_undo_snapshot();
        self.rope.insert(char_idx, text);
        self.revision = self.revision.wrapping_add(1);

        let new_end_byte = start_byte + text.len();
        let (new_end_row, new_end_col) = byte_to_row_col(&self.rope, new_end_byte);

        Ok(Some(TextEditDelta {
            start_byte,
            old_end_byte: start_byte,
            new_end_byte,
            start_row,
            start_col,
            old_end_row: start_row,
            old_end_col: start_col,
            new_end_row,
            new_end_col,
        }))
    }

    pub fn remove_range(
        &mut self,
        start: usize,
        end: usize,
    ) -> Result<Option<TextEditDelta>, EditorError> {
        let len = self.rope.len_chars();
        if start > end || end > len {
            return Err(EditorError::InvalidRange { start, end, len });
        }
        if start == end {
            return Ok(None);
        }
        let start_byte = self.rope.char_to_byte(start);
        let old_end_byte = self.rope.char_to_byte(end);
        let (start_row, start_col) = byte_to_row_col(&self.rope, start_byte);
        let (old_end_row, old_end_col) = byte_to_row_col(&self.rope, old_end_byte);

        self.push_undo_snapshot();
        self.rope.remove(start..end);
        self.revision = self.revision.wrapping_add(1);

        Ok(Some(TextEditDelta {
            start_byte,
            old_end_byte,
            new_end_byte: start_byte,
            start_row,
            start_col,
            old_end_row,
            old_end_col,
            new_end_row: start_row,
            new_end_col: start_col,
        }))
    }

    /// Replaces the entire buffer if `new_text` differs from the current rope contents.
    /// Returns the minimal changed `TextEditDelta` for incremental `tree-sitter` reparsing.
    pub fn replace_all(&mut self, new_text: &str) -> Option<TextEditDelta> {
        if self.rope.len_bytes() == new_text.len() && self.rope == new_text {
            return None;
        }
        let old_text = self.rope.to_string();
        let old_rope = self.rope.clone();
        let new_rope = Rope::from_str(new_text);
        let delta = compute_text_delta(&old_text, new_text, &old_rope, &new_rope);

        self.push_undo_snapshot();
        self.rope = new_rope;
        self.revision = self.revision.wrapping_add(1);
        Some(delta)
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop_back() else {
            return false;
        };
        let current = std::mem::replace(&mut self.rope, previous);
        self.redo_stack.push(current);
        self.revision = self.revision.wrapping_sub(1);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.rope, next);
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(current);
        self.revision = self.revision.wrapping_add(1);
        true
    }
}

/// Converts a UTF-8 byte offset in `rope` into a 0-based `(row, byte_column)` pair.
pub fn byte_to_row_col(rope: &Rope, byte_idx: usize) -> (usize, usize) {
    let clamped = byte_idx.min(rope.len_bytes());
    let row = rope.byte_to_line(clamped);
    let line_start = rope.line_to_byte(row);
    (row, clamped.saturating_sub(line_start))
}

fn compute_text_delta(
    old_text: &str,
    new_text: &str,
    old_rope: &Rope,
    new_rope: &Rope,
) -> TextEditDelta {
    let old_bytes = old_text.as_bytes();
    let new_bytes = new_text.as_bytes();

    // Find common prefix clamped to valid UTF-8 char boundary.
    let mut prefix = 0usize;
    let min_len = old_bytes.len().min(new_bytes.len());
    while prefix < min_len && old_bytes[prefix] == new_bytes[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!old_text.is_char_boundary(prefix) || !new_text.is_char_boundary(prefix)) {
        prefix -= 1;
    }

    // Find common suffix after the prefix, clamped to char boundaries.
    let mut old_end = old_bytes.len();
    let mut new_end = new_bytes.len();
    while old_end > prefix && new_end > prefix && old_bytes[old_end - 1] == new_bytes[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    while old_end < old_bytes.len() && !old_text.is_char_boundary(old_end) {
        old_end += 1;
    }
    while new_end < new_bytes.len() && !new_text.is_char_boundary(new_end) {
        new_end += 1;
    }

    let (start_row, start_col) = byte_to_row_col(old_rope, prefix);
    let (old_end_row, old_end_col) = byte_to_row_col(old_rope, old_end);
    let (new_end_row, new_end_col) = byte_to_row_col(new_rope, new_end);

    TextEditDelta {
        start_byte: prefix,
        old_end_byte: old_end,
        new_end_byte: new_end,
        start_row,
        start_col,
        old_end_row,
        old_end_col,
        new_end_row,
        new_end_col,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_insert_remove_undo_redo_and_dirty_tracking() {
        let mut buf = TextBuffer::from_str("hello");
        assert!(!buf.is_dirty());
        assert_eq!(buf.len_lines(), 1);

        buf.insert_at(5, " world\nline2").expect("insert");
        assert!(buf.is_dirty());
        assert_eq!(buf.text(), "hello world\nline2");
        assert_eq!(buf.len_lines(), 2);

        buf.remove_range(5, 11).expect("remove");
        assert_eq!(buf.text(), "hello\nline2");

        assert!(buf.undo());
        assert_eq!(buf.text(), "hello world\nline2");
        assert!(buf.undo());
        assert_eq!(buf.text(), "hello");
        assert!(!buf.is_dirty());

        assert!(buf.redo());
        assert_eq!(buf.text(), "hello world\nline2");
        buf.mark_saved();
        assert!(!buf.is_dirty());
    }

    #[test]
    fn replace_all_ignores_noop_and_computes_minimal_delta() {
        let mut buf = TextBuffer::from_str("int x = 1;\n");
        assert!(buf.replace_all("int x = 1;\n").is_none());
        assert!(!buf.can_undo());

        let delta = buf
            .replace_all("int x = 42;\n")
            .expect("edit should produce delta");
        assert_eq!(delta.start_byte, 8);
        assert_eq!(delta.old_end_byte, 9);
        assert_eq!(delta.new_end_byte, 10);
        assert_eq!(delta.start_row, 0);
        assert_eq!(delta.start_col, 8);
        assert!(buf.can_undo());
        assert!(buf.is_dirty());

        assert!(buf.undo());
        assert_eq!(buf.text(), "int x = 1;\n");
    }
}

use crate::error::EditorError;
use ropey::Rope;
use std::collections::VecDeque;

const DEFAULT_MAX_HISTORY: usize = 200;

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

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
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

    pub fn insert_at(&mut self, char_idx: usize, text: &str) -> Result<(), EditorError> {
        let len = self.rope.len_chars();
        if char_idx > len {
            return Err(EditorError::CharIndexOutOfBounds {
                index: char_idx,
                len,
            });
        }
        if text.is_empty() {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.rope.insert(char_idx, text);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn remove_range(&mut self, start: usize, end: usize) -> Result<(), EditorError> {
        let len = self.rope.len_chars();
        if start > end || end > len {
            return Err(EditorError::InvalidRange { start, end, len });
        }
        if start == end {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.rope.remove(start..end);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Replaces the entire buffer if `new_text` differs from the current rope contents.
    /// Returns `true` when an edit was recorded.
    pub fn replace_all(&mut self, new_text: &str) -> bool {
        if self.rope.len_bytes() == new_text.len() && self.rope == new_text {
            return false;
        }
        self.push_undo_snapshot();
        self.rope = Rope::from_str(new_text);
        self.revision = self.revision.wrapping_add(1);
        true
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
    fn replace_all_ignores_noop_and_records_real_change() {
        let mut buf = TextBuffer::from_str("int x = 1;");
        assert!(!buf.replace_all("int x = 1;"));
        assert!(!buf.can_undo());

        assert!(buf.replace_all("int x = 2;"));
        assert!(buf.can_undo());
        assert!(buf.is_dirty());

        assert!(buf.undo());
        assert_eq!(buf.text(), "int x = 1;");
    }
}

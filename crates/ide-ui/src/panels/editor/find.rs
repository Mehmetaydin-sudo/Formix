//! Find & Replace state/matching and LSP completion popup state for the code editor.

use super::*;

/// Interactive state for the in-editor Find & Replace bar (`Ctrl+F` / `Ctrl+H`).
#[derive(Debug, Default)]
pub struct EditorFindState {
    pub open: bool,
    pub show_replace: bool,
    pub focus_find: bool,
    pub query: String,
    pub replacement: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub active_match: usize,
}

impl EditorFindState {
    pub fn open_find(&mut self) {
        self.open = true;
        self.show_replace = false;
        self.focus_find = true;
    }

    pub fn open_replace(&mut self) {
        self.open = true;
        self.show_replace = true;
        self.focus_find = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focus_find = false;
    }
}

/// Finds all non-overlapping UTF-8 byte ranges `(start, end)` matching `query` in `text`.
pub fn find_matches(
    text: &str,
    query: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> Result<Vec<(usize, usize)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = if use_regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let re = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(re
        .find_iter(text)
        .filter(|m| m.start() < m.end())
        .map(|m| (m.start(), m.end()))
        .collect())
}

/// Replaces all non-overlapping matches in `text` and returns `(updated_text, replaced_count)`.
pub fn replace_all_matches(
    text: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> Result<(String, usize), String> {
    let matches = find_matches(text, query, case_sensitive, use_regex)?;
    if matches.is_empty() {
        return Ok((text.to_string(), 0));
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    for &(start, end) in &matches {
        out.push_str(&text[last..start]);
        out.push_str(replacement);
        last = end;
    }
    out.push_str(&text[last..]);
    Ok((out, matches.len()))
}

/// Interactive state for the floating LSP autocomplete popup.
#[derive(Debug, Default)]
pub struct CompletionPopupState {
    pub visible: bool,
    pub request_id: u64,
    pub items: Vec<CompletionItem>,
    pub selected: usize,
    pub anchor_pos: Pos2,
    pub cursor_char_idx: usize,
}

impl CompletionPopupState {
    pub fn close(&mut self) {
        self.visible = false;
        self.items.clear();
        self.selected = 0;
    }

    pub fn show(&mut self, request_id: u64, items: Vec<CompletionItem>) {
        if request_id != self.request_id {
            return;
        }
        if items.is_empty() {
            self.close();
        } else {
            self.items = items;
            self.selected = 0;
            self.visible = true;
        }
    }
}

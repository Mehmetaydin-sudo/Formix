use crate::buffer::{TextBuffer, TextEditDelta};
use crate::syntax::HighlightSpan;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone)]
pub struct EditorTab {
    pub id: TabId,
    pub title: String,
    pub path: Option<PathBuf>,
    pub language_name: Option<String>,
    pub grammar_name: Option<String>,
    pub buffer: TextBuffer,
    /// Cached UTF-8 mirror kept in sync with `buffer` so GUI widgets avoid re-allocating every frame.
    pub edit_cache: String,
    /// Latest syntax-highlight spans computed asynchronously for this tab.
    pub highlight_spans: Arc<Vec<HighlightSpan>>,
    /// Buffer revision that `highlight_spans` corresponds to.
    pub highlighted_revision: u64,
    /// Monotonically increasing document version for LSP `didOpen`/`didChange`.
    pub lsp_version: i32,
}

impl EditorTab {
    pub fn is_dirty(&self) -> bool {
        self.buffer.is_dirty()
    }

    pub fn line_count(&self) -> usize {
        self.buffer.len_lines()
    }

    /// Commits changes edited in `edit_cache` into the `ropey`-backed `TextBuffer`.
    pub fn commit_cache_to_buffer(&mut self) -> Option<TextEditDelta> {
        let delta = self.buffer.replace_all(&self.edit_cache);
        if delta.is_some() {
            self.lsp_version = self.lsp_version.saturating_add(1);
        }
        delta
    }

    /// Refreshes `edit_cache` from `TextBuffer` (e.g. after undo/redo or external reload).
    pub fn refresh_cache_from_buffer(&mut self) {
        self.edit_cache = self.buffer.text();
    }

    pub fn undo(&mut self) -> bool {
        if self.buffer.undo() {
            self.refresh_cache_from_buffer();
            self.lsp_version = self.lsp_version.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if self.buffer.redo() {
            self.refresh_cache_from_buffer();
            self.lsp_version = self.lsp_version.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn set_highlight_spans(&mut self, revision: u64, spans: Vec<HighlightSpan>) {
        if revision >= self.highlighted_revision || self.highlight_spans.is_empty() {
            self.highlight_spans = Arc::new(spans);
            self.highlighted_revision = revision;
        }
    }
}

/// Manages open editor tabs and active selection.
#[derive(Debug, Default)]
pub struct TabManager {
    tabs: Vec<EditorTab>,
    active_id: Option<TabId>,
    next_id: u64,
    untitled_counter: u64,
}

impl TabManager {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> TabId {
        self.next_id += 1;
        TabId(self.next_id)
    }

    pub fn tabs(&self) -> &[EditorTab] {
        &self.tabs
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active_id
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn set_active(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_id = Some(id);
            true
        } else {
            false
        }
    }

    pub fn active_tab(&self) -> Option<&EditorTab> {
        let active = self.active_id?;
        self.tabs.iter().find(|t| t.id == active)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        let active = self.active_id?;
        self.tabs.iter_mut().find(|t| t.id == active)
    }

    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut EditorTab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn find_by_path(&self, path: &Path) -> Option<TabId> {
        self.tabs
            .iter()
            .find(|t| t.path.as_deref() == Some(path))
            .map(|t| t.id)
    }

    /// Opens a file into a tab or activates the existing tab if already open.
    pub fn open_file(
        &mut self,
        path: PathBuf,
        content: String,
        language_name: Option<String>,
        grammar_name: Option<String>,
    ) -> TabId {
        if let Some(existing_id) = self.find_by_path(&path) {
            self.active_id = Some(existing_id);
            return existing_id;
        }

        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| path.display().to_string());

        let id = self.alloc_id();
        let buffer = TextBuffer::from_str(&content);
        let tab = EditorTab {
            id,
            title,
            path: Some(path),
            language_name,
            grammar_name,
            buffer,
            edit_cache: content,
            highlight_spans: Arc::new(Vec::new()),
            highlighted_revision: 0,
            lsp_version: 1,
        };
        self.tabs.push(tab);
        self.active_id = Some(id);
        id
    }

    pub fn new_untitled(&mut self) -> TabId {
        self.untitled_counter += 1;
        let id = self.alloc_id();
        let title = format!("Untitled-{}", self.untitled_counter);
        let tab = EditorTab {
            id,
            title,
            path: None,
            language_name: None,
            grammar_name: None,
            buffer: TextBuffer::new(),
            edit_cache: String::new(),
            highlight_spans: Arc::new(Vec::new()),
            highlighted_revision: 0,
            lsp_version: 1,
        };
        self.tabs.push(tab);
        self.active_id = Some(id);
        id
    }

    /// Closes the tab with `id`, returning the removed tab so callers can notify LSP `didClose`.
    pub fn close_tab(&mut self, id: TabId) -> Option<EditorTab> {
        let pos = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(pos);

        if self.active_id == Some(id) {
            if self.tabs.is_empty() {
                self.active_id = None;
            } else {
                let next_pos = pos.min(self.tabs.len() - 1);
                self.active_id = Some(self.tabs[next_pos].id);
            }
        }
        Some(removed)
    }

    pub fn mark_saved_by_path(&mut self, path: &Path) {
        if let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|t| t.path.as_deref() == Some(path))
        {
            tab.buffer.mark_saved();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manages_multiple_tabs_deduplicates_paths_and_closes_cleanly() {
        let mut mgr = TabManager::new();
        let p1 = PathBuf::from("src/main.c");
        let p2 = PathBuf::from("src/app.cs");

        let id1 = mgr.open_file(
            p1.clone(),
            "int main() {}".into(),
            Some("C".into()),
            Some("c".into()),
        );
        let id2 = mgr.open_file(
            p2.clone(),
            "class App {}".into(),
            Some("C#".into()),
            Some("csharp".into()),
        );
        assert_eq!(mgr.tabs().len(), 2);
        assert_eq!(mgr.active_id(), Some(id2));

        // Re-opening p1 focuses id1 without creating a duplicate tab.
        let id1_again = mgr.open_file(p1, "ignored".into(), Some("C".into()), Some("c".into()));
        assert_eq!(id1_again, id1);
        assert_eq!(mgr.tabs().len(), 2);
        assert_eq!(mgr.active_id(), Some(id1));

        assert!(mgr.close_tab(id1).is_some());
        assert_eq!(mgr.tabs().len(), 1);
        assert_eq!(mgr.active_id(), Some(id2));

        let untitled = mgr.new_untitled();
        assert_eq!(mgr.active_id(), Some(untitled));
        assert_eq!(mgr.tabs().len(), 2);
    }
}

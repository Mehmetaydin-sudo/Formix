pub mod breakpoints;
pub mod buffer;
pub mod editing;
pub mod error;
pub mod syntax;
pub mod tabs;

pub use breakpoints::BreakpointStore;
pub use buffer::{byte_to_row_col, TextBuffer, TextEditDelta};
pub use editing::{
    apply_multi_cursor_replace, auto_close_pair, comment_prefix_for_extension, detect_fold_regions,
    duplicate_lines, extract_document_symbols, indent_or_outdent_lines, line_col_to_char_index,
    move_lines_vertical, select_next_occurrence, toggle_line_comments, DocumentSymbol, FoldRegion,
    MultiCursorSelection,
};
pub use error::EditorError;
pub use syntax::{GrammarId, HighlightSpan, TokenKind, TreeSitterHighlighter};
pub use tabs::{EditorTab, TabId, TabManager};

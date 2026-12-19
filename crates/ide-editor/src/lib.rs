pub mod breakpoints;
pub mod buffer;
pub mod editing;
pub mod error;
pub mod syntax;
pub mod tabs;

pub use breakpoints::BreakpointStore;
pub use buffer::{byte_to_row_col, TextBuffer, TextEditDelta};
pub use editing::{
    auto_close_pair, detect_fold_regions, duplicate_lines, indent_or_outdent_lines,
    move_lines_vertical, FoldRegion,
};
pub use error::EditorError;
pub use syntax::{GrammarId, HighlightSpan, TokenKind, TreeSitterHighlighter};
pub use tabs::{EditorTab, TabId, TabManager};

pub mod buffer;
pub mod error;
pub mod syntax;
pub mod tabs;

pub use buffer::TextBuffer;
pub use error::EditorError;
pub use syntax::{HighlightKind, HighlightSpan, PlainTextHighlighter, SyntaxHighlighter};
pub use tabs::{EditorTab, TabId, TabManager};

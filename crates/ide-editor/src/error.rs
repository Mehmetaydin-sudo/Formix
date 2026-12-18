use thiserror::Error;

#[derive(Debug, Error)]
pub enum EditorError {
    #[error("character index {index} out of bounds (len: {len})")]
    CharIndexOutOfBounds { index: usize, len: usize },

    #[error("invalid range {start}..{end} (len: {len})")]
    InvalidRange {
        start: usize,
        end: usize,
        len: usize,
    },

    #[error("tab not found: {0}")]
    TabNotFound(u64),

    #[error("failed to initialize tree-sitter grammar: {0}")]
    GrammarInit(String),
}

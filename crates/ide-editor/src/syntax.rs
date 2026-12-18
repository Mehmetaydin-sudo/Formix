use std::ops::Range;

/// Semantic token category for syntax highlighting (populated by `tree-sitter` in Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    Plain,
    Keyword,
    TypeName,
    Function,
    StringLiteral,
    NumberLiteral,
    Comment,
    Operator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    pub byte_range: Range<usize>,
    pub kind: HighlightKind,
}

/// Extension point for Phase 2 `tree-sitter` highlighters.
pub trait SyntaxHighlighter: Send + Sync {
    fn highlight(&self, source: &str) -> Vec<HighlightSpan>;
}

#[derive(Debug, Default)]
pub struct PlainTextHighlighter;

impl SyntaxHighlighter for PlainTextHighlighter {
    fn highlight(&self, source: &str) -> Vec<HighlightSpan> {
        if source.is_empty() {
            Vec::new()
        } else {
            vec![HighlightSpan {
                byte_range: 0..source.len(),
                kind: HighlightKind::Plain,
            }]
        }
    }
}

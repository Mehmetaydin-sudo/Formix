use crate::buffer::TextEditDelta;
use crate::error::EditorError;
use tree_sitter::{InputEdit, Language, Node, Parser, Point, Tree};

/// Semantic syntax category used by UI themes to colorize source code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    Type,
    Function,
    String,
    Number,
    Comment,
    Operator,
    Preprocessor,
    Punctuation,
}

/// Language-agnostic highlighted byte span produced by `TreeSitterHighlighter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: usize,
    pub end_byte: usize,
    pub token_kind: TokenKind,
}

/// Supported built-in `tree-sitter` grammars loaded by name from TOML profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GrammarId {
    C,
    Cpp,
    CSharp,
    Python,
    Rust,
}

impl GrammarId {
    pub fn from_profile_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "c" => Some(Self::C),
            "cpp" | "c++" | "cxx" => Some(Self::Cpp),
            "csharp" | "c-sharp" | "c_sharp" | "c#" => Some(Self::CSharp),
            "python" | "py" => Some(Self::Python),
            "rust" | "rs" => Some(Self::Rust),
            _ => None,
        }
    }

    pub fn language(self) -> Language {
        match self {
            Self::C => tree_sitter_c::LANGUAGE.into(),
            Self::Cpp => tree_sitter_cpp::LANGUAGE.into(),
            Self::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
        }
    }
}

/// Incremental `tree-sitter`-backed syntax highlighter for C, C++, and C#.
pub struct TreeSitterHighlighter {
    grammar: GrammarId,
    parser: Parser,
    tree: Option<Tree>,
}

impl TreeSitterHighlighter {
    pub fn new(grammar: GrammarId) -> Result<Self, EditorError> {
        let mut parser = Parser::new();
        parser
            .set_language(&grammar.language())
            .map_err(|err| EditorError::GrammarInit(err.to_string()))?;
        Ok(Self {
            grammar,
            parser,
            tree: None,
        })
    }

    pub fn from_grammar_name(name: &str) -> Result<Option<Self>, EditorError> {
        match GrammarId::from_profile_name(name) {
            Some(id) => Ok(Some(Self::new(id)?)),
            None => Ok(None),
        }
    }

    pub fn grammar(&self) -> GrammarId {
        self.grammar
    }

    /// Resets cached parse tree and performs a full parse.
    pub fn parse_full(&mut self, source: &str) -> Vec<HighlightSpan> {
        self.tree = None;
        self.parse_incremental(source, None)
    }

    /// Incrementally updates the syntax tree when `delta` is provided, falling back to a full
    /// parse if no previous tree exists.
    pub fn parse_incremental(
        &mut self,
        source: &str,
        delta: Option<&TextEditDelta>,
    ) -> Vec<HighlightSpan> {
        if let (Some(tree), Some(edit)) = (self.tree.as_mut(), delta) {
            let ts_edit = InputEdit {
                start_byte: edit.start_byte,
                old_end_byte: edit.old_end_byte,
                new_end_byte: edit.new_end_byte,
                start_position: Point {
                    row: edit.start_row,
                    column: edit.start_col,
                },
                old_end_position: Point {
                    row: edit.old_end_row,
                    column: edit.old_end_col,
                },
                new_end_position: Point {
                    row: edit.new_end_row,
                    column: edit.new_end_col,
                },
            };
            tree.edit(&ts_edit);
            self.tree = self.parser.parse(source, Some(tree));
        } else {
            self.tree = self.parser.parse(source, None);
        }

        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };

        collect_highlight_spans(tree.root_node(), source)
    }
}

/// Iterative syntax-tree walker that classifies leaves and compound literals into `HighlightSpan`s.
fn collect_highlight_spans(root: Node<'_>, source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let mut cursor = root.walk();
    let mut reached_root = false;

    while !reached_root {
        let node = cursor.node();
        let kind = node.kind();

        // Check compound tokens that should be highlighted as one span without descending further.
        if let Some(compound_kind) = classify_compound_node(kind) {
            push_span(
                &mut spans,
                node.start_byte(),
                node.end_byte(),
                compound_kind,
            );
        } else if node.child_count() == 0 {
            if let Some(token_kind) = classify_leaf_node(node, source) {
                push_span(&mut spans, node.start_byte(), node.end_byte(), token_kind);
            }
        } else if cursor.goto_first_child() {
            continue;
        }

        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                reached_root = true;
                break;
            }
        }
    }

    spans
}

fn push_span(spans: &mut Vec<HighlightSpan>, start: usize, end: usize, token_kind: TokenKind) {
    if start >= end || token_kind == TokenKind::Plain {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if start < last.end_byte {
            return;
        }
        if last.end_byte == start && last.token_kind == token_kind {
            last.end_byte = end;
            return;
        }
    }
    spans.push(HighlightSpan {
        start_byte: start,
        end_byte: end,
        token_kind,
    });
}

fn classify_compound_node(kind: &str) -> Option<TokenKind> {
    match kind {
        "comment" | "line_comment" | "block_comment" => Some(TokenKind::Comment),
        "string"
        | "string_literal"
        | "raw_string_literal"
        | "verbatim_string_literal"
        | "char_literal"
        | "character_literal"
        | "system_lib_string" => Some(TokenKind::String),
        "number_literal" | "integer_literal" | "float_literal" | "real_literal" | "integer"
        | "float" => Some(TokenKind::Number),
        _ => None,
    }
}

fn classify_leaf_node(node: Node<'_>, source: &str) -> Option<TokenKind> {
    let kind = node.kind();
    let start = node.start_byte();
    let end = node.end_byte();
    if start >= end
        || end > source.len()
        || !source.is_char_boundary(start)
        || !source.is_char_boundary(end)
    {
        return None;
    }
    let text = &source[start..end];

    // Comments, strings, and numbers that appear directly as leaves.
    match kind {
        "comment" | "line_comment" | "block_comment" => return Some(TokenKind::Comment),
        "string_literal_fragment"
        | "string_content"
        | "escape_sequence"
        | "interpolated_string_text"
        | "system_lib_string"
        | "\""
        | "'" => return Some(TokenKind::String),
        "number_literal" | "integer_literal" | "float_literal" | "real_literal" | "integer"
        | "float" => {
            return Some(TokenKind::Number);
        }
        "primitive_type" | "type_identifier" | "predefined_type" | "sized_type_specifier" => {
            return Some(TokenKind::Type);
        }
        "preproc_directive" | "preproc_arg" => return Some(TokenKind::Preprocessor),
        "true" | "false" | "none" | "null" | "nullptr" | "boolean_literal" | "null_literal"
        | "mutable_specifier" | "self" | "crate" | "super" => {
            return Some(TokenKind::Keyword);
        }
        _ => {}
    }

    // Preprocessor directives (`#include`, `#define`, `#pragma`, etc.) and C# `using` directives.
    if text.starts_with('#') || is_preprocessor_token(kind, node) {
        return Some(TokenKind::Preprocessor);
    }

    // Identifiers resolved using immediate parent AST context.
    if matches!(
        kind,
        "identifier" | "field_identifier" | "namespace_identifier"
    ) {
        return classify_identifier_by_context(node, kind);
    }

    // Anonymous keyword tokens (e.g. `if`, `return`, `class`, `public`, `static`, `void`).
    if !node.is_named() {
        if is_keyword_text(text) {
            return Some(TokenKind::Keyword);
        }
        if is_operator_text(text) {
            return Some(TokenKind::Operator);
        }
        if is_punctuation_text(text) {
            return Some(TokenKind::Punctuation);
        }
    }

    if matches!(
        kind,
        "storage_class_specifier" | "type_qualifier" | "modifier" | "auto" | "this" | "base"
    ) {
        return Some(TokenKind::Keyword);
    }

    None
}

fn is_preprocessor_token(kind: &str, node: Node<'_>) -> bool {
    if matches!(
        kind,
        "#include"
            | "#define"
            | "#ifdef"
            | "#ifndef"
            | "#if"
            | "#else"
            | "#elif"
            | "#endif"
            | "#pragma"
            | "#undef"
            | "#region"
            | "#endregion"
    ) {
        return true;
    }

    // Treat C# `using` in `using_directive` (e.g. `using System;`) as Preprocessor per spec.
    if kind == "using" {
        if let Some(parent) = node.parent() {
            if parent.kind() == "using_directive" {
                return true;
            }
        }
    }

    false
}

fn classify_identifier_by_context(node: Node<'_>, kind: &str) -> Option<TokenKind> {
    let parent = node.parent()?;
    let parent_kind = parent.kind();

    match parent_kind {
        // Function/method definitions & declarations in C, C++, C#, Python, Rust
        "function_declarator"
        | "function_definition"
        | "function_item"
        | "function_signature_item"
        | "method_declaration"
        | "local_function_statement"
        | "constructor_declaration"
        | "destructor_declaration" => {
            if is_name_or_declarator_child(node, parent) {
                return Some(TokenKind::Function);
            }
        }
        // Rust macro invocations: `println!(...)`, `vec![...]`
        "macro_invocation" => {
            if let Some(mac) = parent.child_by_field_name("macro") {
                if mac.id() == node.id() {
                    return Some(TokenKind::Function);
                }
            }
        }
        // Direct function calls: `printf(...)`, `DoWork(...)`, `print(...)`
        "call_expression" | "invocation_expression" | "call" => {
            if let Some(func) = parent.child_by_field_name("function") {
                if func.id() == node.id() {
                    return Some(TokenKind::Function);
                }
            }
        }
        // Member calls: `Console.WriteLine(...)`, `obj.Run()`, `ptr->Run()`, `self.show()`
        "field_expression" | "member_access_expression" | "attribute" => {
            if let Some(grand) = parent.parent() {
                if matches!(
                    grand.kind(),
                    "call_expression" | "invocation_expression" | "call"
                ) {
                    if let Some(name_node) = parent
                        .child_by_field_name("field")
                        .or_else(|| parent.child_by_field_name("name"))
                        .or_else(|| parent.child_by_field_name("attribute"))
                    {
                        if name_node.id() == node.id() {
                            return Some(TokenKind::Function);
                        }
                    }
                }
            }
        }
        // Qualified function call: `std::cout` / `Ns::Func()`
        "qualified_identifier" => {
            if let Some(grand) = parent.parent() {
                if matches!(
                    grand.kind(),
                    "call_expression" | "function_declarator" | "invocation_expression"
                ) {
                    if let Some(name_node) = parent.child_by_field_name("name") {
                        if name_node.id() == node.id() {
                            return Some(TokenKind::Function);
                        }
                    }
                }
            }
        }
        // Type declarations in C / C++ / C# / Python
        "class_declaration"
        | "class_definition"
        | "struct_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "class_specifier"
        | "struct_specifier"
        | "enum_specifier"
        | "object_creation_expression" => {
            if let Some(name_node) = parent
                .child_by_field_name("name")
                .or_else(|| parent.child_by_field_name("type"))
            {
                if name_node.id() == node.id() {
                    return Some(TokenKind::Type);
                }
            }
        }
        // Variable/parameter/return type positions in C#
        "variable_declaration" | "parameter" | "field_declaration" | "property_declaration" => {
            if let Some(type_node) = parent.child_by_field_name("type") {
                if type_node.id() == node.id() {
                    return Some(TokenKind::Type);
                }
            }
        }
        _ => {}
    }

    if kind == "namespace_identifier" {
        return Some(TokenKind::Type);
    }

    None
}

fn is_name_or_declarator_child(node: Node<'_>, parent: Node<'_>) -> bool {
    if let Some(decl) = parent.child_by_field_name("declarator") {
        if decl.id() == node.id() {
            return true;
        }
    }
    if let Some(name) = parent.child_by_field_name("name") {
        if name.id() == node.id() {
            return true;
        }
    }
    false
}

fn is_keyword_text(text: &str) -> bool {
    matches!(
        text,
        "abstract"
            | "and"
            | "as"
            | "assert"
            | "async"
            | "auto"
            | "await"
            | "base"
            | "bool"
            | "break"
            | "case"
            | "catch"
            | "checked"
            | "class"
            | "co_await"
            | "co_return"
            | "co_yield"
            | "concept"
            | "const"
            | "consteval"
            | "constexpr"
            | "constinit"
            | "continue"
            | "decltype"
            | "def"
            | "default"
            | "del"
            | "delegate"
            | "delete"
            | "do"
            | "elif"
            | "else"
            | "enum"
            | "event"
            | "except"
            | "explicit"
            | "extern"
            | "false"
            | "False"
            | "final"
            | "finally"
            | "fixed"
            | "fn"
            | "for"
            | "foreach"
            | "friend"
            | "from"
            | "get"
            | "global"
            | "goto"
            | "if"
            | "impl"
            | "implicit"
            | "import"
            | "in"
            | "init"
            | "inline"
            | "interface"
            | "internal"
            | "is"
            | "lambda"
            | "let"
            | "lock"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "mutable"
            | "namespace"
            | "new"
            | "noexcept"
            | "None"
            | "nonlocal"
            | "not"
            | "null"
            | "nullptr"
            | "operator"
            | "or"
            | "out"
            | "override"
            | "params"
            | "partial"
            | "pass"
            | "private"
            | "protected"
            | "pub"
            | "public"
            | "raise"
            | "readonly"
            | "record"
            | "ref"
            | "register"
            | "requires"
            | "return"
            | "sealed"
            | "self"
            | "Self"
            | "set"
            | "sizeof"
            | "stackalloc"
            | "static"
            | "static_assert"
            | "struct"
            | "super"
            | "switch"
            | "template"
            | "this"
            | "throw"
            | "trait"
            | "true"
            | "True"
            | "try"
            | "type"
            | "typedef"
            | "typeid"
            | "typename"
            | "typeof"
            | "unchecked"
            | "union"
            | "unsafe"
            | "unsigned"
            | "use"
            | "using"
            | "var"
            | "virtual"
            | "void"
            | "volatile"
            | "where"
            | "while"
            | "with"
            | "yield"
            | "crate"
            | "dyn"
    )
}

fn is_operator_text(text: &str) -> bool {
    matches!(
        text,
        "+" | "-"
            | "*"
            | "/"
            | "%"
            | "="
            | "=="
            | "!="
            | "<"
            | "<="
            | ">"
            | ">="
            | "&&"
            | "||"
            | "!"
            | "&"
            | "|"
            | "^"
            | "~"
            | "<<"
            | ">>"
            | "->"
            | "::"
            | "=>"
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "&="
            | "|="
            | "^="
            | "<<="
            | ">>="
            | "++"
            | "--"
            | "?"
            | "??"
            | "?."
            | "??="
    )
}

fn is_punctuation_text(text: &str) -> bool {
    matches!(
        text,
        "(" | ")" | "{" | "}" | "[" | "]" | ";" | "," | "." | ":"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::TextBuffer;

    fn has_token(spans: &[HighlightSpan], src: &str, expected_text: &str, kind: TokenKind) -> bool {
        spans.iter().any(|s| {
            s.token_kind == kind
                && s.end_byte <= src.len()
                && &src[s.start_byte..s.end_byte] == expected_text
        })
    }

    #[test]
    fn highlights_c_source_correctly() {
        let src = r#"#include <stdio.h>
// greeting
int main(void) {
    printf("Hello %d\n", 42);
    return 0;
}
"#;
        let mut hl = TreeSitterHighlighter::new(GrammarId::C).expect("C grammar");
        let spans = hl.parse_full(src);
        assert!(!spans.is_empty());
        assert!(has_token(&spans, src, "#include", TokenKind::Preprocessor));
        assert!(has_token(&spans, src, "int", TokenKind::Type));
        assert!(has_token(&spans, src, "main", TokenKind::Function));
        assert!(has_token(&spans, src, "printf", TokenKind::Function));
        assert!(has_token(&spans, src, "return", TokenKind::Keyword));
        assert!(has_token(&spans, src, "42", TokenKind::Number));
        assert!(has_token(&spans, src, "// greeting", TokenKind::Comment));
        assert!(has_token(&spans, src, "\"Hello %d\\n\"", TokenKind::String));
    }

    #[test]
    fn highlights_cpp_source_correctly() {
        let src = r#"#include <vector>
class Widget {
public:
    int count() const { return 7; }
};
"#;
        let mut hl = TreeSitterHighlighter::new(GrammarId::Cpp).expect("C++ grammar");
        let spans = hl.parse_full(src);
        assert!(!spans.is_empty());
        assert!(has_token(&spans, src, "#include", TokenKind::Preprocessor));
        assert!(has_token(&spans, src, "class", TokenKind::Keyword));
        assert!(has_token(&spans, src, "Widget", TokenKind::Type));
        assert!(has_token(&spans, src, "public", TokenKind::Keyword));
        assert!(has_token(&spans, src, "count", TokenKind::Function));
        assert!(has_token(&spans, src, "return", TokenKind::Keyword));
        assert!(has_token(&spans, src, "7", TokenKind::Number));
    }

    #[test]
    fn highlights_csharp_source_and_supports_incremental_edit() {
        let mut buf = TextBuffer::from_str(
            r#"using System;
public class Program {
    public static void Main() {
        Console.WriteLine("Merhaba");
    }
}
"#,
        );
        let mut hl = TreeSitterHighlighter::new(GrammarId::CSharp).expect("C# grammar");
        let initial_src = buf.text();
        let spans = hl.parse_full(&initial_src);
        assert!(!spans.is_empty());
        assert!(has_token(
            &spans,
            &initial_src,
            "using",
            TokenKind::Preprocessor
        ));
        assert!(has_token(
            &spans,
            &initial_src,
            "public",
            TokenKind::Keyword
        ));
        assert!(has_token(&spans, &initial_src, "class", TokenKind::Keyword));
        assert!(has_token(&spans, &initial_src, "Program", TokenKind::Type));
        assert!(has_token(&spans, &initial_src, "Main", TokenKind::Function));
        assert!(has_token(
            &spans,
            &initial_src,
            "WriteLine",
            TokenKind::Function
        ));
        assert!(has_token(
            &spans,
            &initial_src,
            "\"Merhaba\"",
            TokenKind::String
        ));

        let updated = initial_src.replace("\"Merhaba\"", "\"Dünya\"");
        let delta = buf.replace_all(&updated).expect("delta");
        let updated_src = buf.text();
        let spans_after = hl.parse_incremental(&updated_src, Some(&delta));
        assert!(has_token(
            &spans_after,
            &updated_src,
            "\"Dünya\"",
            TokenKind::String
        ));
    }

    #[test]
    fn highlights_python_source_correctly() {
        let src = r#"# Python greeting
class Greeter:
    def hello(self, name):
        print("Merhaba", 42)
        return True
"#;
        let mut hl = TreeSitterHighlighter::new(GrammarId::Python).expect("Python grammar");
        let spans = hl.parse_full(src);
        assert!(!spans.is_empty());
        assert!(has_token(
            &spans,
            src,
            "# Python greeting",
            TokenKind::Comment
        ));
        assert!(has_token(&spans, src, "class", TokenKind::Keyword));
        assert!(has_token(&spans, src, "Greeter", TokenKind::Type));
        assert!(has_token(&spans, src, "def", TokenKind::Keyword));
        assert!(has_token(&spans, src, "hello", TokenKind::Function));
        assert!(has_token(&spans, src, "print", TokenKind::Function));
        assert!(has_token(&spans, src, "\"Merhaba\"", TokenKind::String));
        assert!(has_token(&spans, src, "42", TokenKind::Number));
        assert!(has_token(&spans, src, "return", TokenKind::Keyword));
    }

    #[test]
    fn highlights_rust_source_correctly() {
        let src = r#"// Rust greeting
pub struct Greeter {
    pub count: usize,
}

impl Greeter {
    pub fn hello(&mut self) -> bool {
        println!("Merhaba", 42);
        true
    }
}
"#;
        let mut hl = TreeSitterHighlighter::new(GrammarId::Rust).expect("Rust grammar");
        let spans = hl.parse_full(src);
        assert!(!spans.is_empty());
        assert!(has_token(
            &spans,
            src,
            "// Rust greeting",
            TokenKind::Comment
        ));
        assert!(has_token(&spans, src, "pub", TokenKind::Keyword));
        assert!(has_token(&spans, src, "struct", TokenKind::Keyword));
        assert!(has_token(&spans, src, "Greeter", TokenKind::Type));
        assert!(has_token(&spans, src, "fn", TokenKind::Keyword));
        assert!(has_token(&spans, src, "hello", TokenKind::Function));
        assert!(has_token(&spans, src, "println", TokenKind::Function));
        assert!(has_token(&spans, src, "\"Merhaba\"", TokenKind::String));
        assert!(has_token(&spans, src, "42", TokenKind::Number));
    }
}

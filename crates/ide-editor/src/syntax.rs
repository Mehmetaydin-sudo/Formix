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

/// Supported built-in syntax highlighting grammars loaded by name from TOML profiles or extensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GrammarId {
    C,
    Cpp,
    CSharp,
    Python,
    Rust,
    JavaScript,
    TypeScript,
    Html,
    Css,
    Json,
    Toml,
    Slint,
    Dart,
}

impl GrammarId {
    pub fn from_profile_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "c" => Some(Self::C),
            "cpp" | "c++" | "cxx" => Some(Self::Cpp),
            "csharp" | "c-sharp" | "c_sharp" | "c#" => Some(Self::CSharp),
            "python" | "py" => Some(Self::Python),
            "rust" | "rs" => Some(Self::Rust),
            "javascript" | "js" | "jsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            "typescript" | "ts" | "tsx" | "react" => Some(Self::TypeScript),
            "html" | "htm" | "web" | "xml" | "svg" => Some(Self::Html),
            "css" | "scss" => Some(Self::Css),
            "json" => Some(Self::Json),
            "toml" => Some(Self::Toml),
            "slint" => Some(Self::Slint),
            "dart" | "flutter" => Some(Self::Dart),
            _ => None,
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        Self::from_profile_name(ext)
    }

    pub fn tree_sitter_language(self) -> Option<Language> {
        match self {
            Self::C => Some(tree_sitter_c::LANGUAGE.into()),
            Self::Cpp => Some(tree_sitter_cpp::LANGUAGE.into()),
            Self::CSharp => Some(tree_sitter_c_sharp::LANGUAGE.into()),
            Self::Python => Some(tree_sitter_python::LANGUAGE.into()),
            Self::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
            _ => None,
        }
    }

    pub fn language(self) -> Language {
        self.tree_sitter_language()
            .unwrap_or_else(|| tree_sitter_c::LANGUAGE.into())
    }
}

/// Incremental `tree-sitter` + fast lexical syntax highlighter for 13 languages.
pub struct TreeSitterHighlighter {
    grammar: GrammarId,
    parser: Option<Parser>,
    tree: Option<Tree>,
}

impl TreeSitterHighlighter {
    pub fn new(grammar: GrammarId) -> Result<Self, EditorError> {
        let parser = if let Some(lang) = grammar.tree_sitter_language() {
            let mut p = Parser::new();
            p.set_language(&lang)
                .map_err(|err| EditorError::GrammarInit(err.to_string()))?;
            Some(p)
        } else {
            None
        };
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
    /// parse if no previous tree exists. Non-tree-sitter grammars use the fast lexical engine.
    pub fn parse_incremental(
        &mut self,
        source: &str,
        delta: Option<&TextEditDelta>,
    ) -> Vec<HighlightSpan> {
        let Some(parser) = self.parser.as_mut() else {
            return lex_highlight(self.grammar, source);
        };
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
            self.tree = parser.parse(source, Some(tree));
        } else {
            self.tree = parser.parse(source, None);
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

/// Fast O(n) streaming lexical highlighter for TypeScript/TSX/JS, HTML, CSS, JSON, TOML, Slint & Dart.
fn lex_highlight(grammar: GrammarId, source: &str) -> Vec<HighlightSpan> {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut spans = Vec::with_capacity(len / 8);

    while i < len {
        let b = bytes[i];
        // Line comments: // (JS/TS/CSS/Slint/Dart) or # (TOML)
        if b == b'/'
            && i + 1 < len
            && bytes[i + 1] == b'/'
            && !matches!(grammar, GrammarId::Html | GrammarId::Json)
        {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Comment,
            });
            continue;
        }
        if b == b'#' && matches!(grammar, GrammarId::Toml) {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Comment,
            });
            continue;
        }
        // Block comments: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Comment,
            });
            continue;
        }
        // HTML comments: <!-- ... -->
        if matches!(grammar, GrammarId::Html) && bytes[i..].starts_with(b"<!--") {
            let start = i;
            i += 4;
            if let Some(rel) = bytes[i..].windows(3).position(|w| w == b"-->") {
                i += rel + 3;
            } else {
                i = len;
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Comment,
            });
            continue;
        }
        // Strings: "...", '...', `...`
        if b == b'"'
            || b == b'\''
            || (b == b'`' && matches!(grammar, GrammarId::JavaScript | GrammarId::TypeScript))
        {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    let next_len = if source.is_char_boundary(i + 1) {
                        source[i + 1..]
                            .chars()
                            .next()
                            .map(|c| c.len_utf8())
                            .unwrap_or(1)
                    } else {
                        1
                    };
                    i = (i + 1 + next_len).min(len);
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            // In JSON, keys followed by `:` highlight as Preprocessor/Property
            let mut kind = TokenKind::String;
            if matches!(grammar, GrammarId::Json) {
                let mut j = i;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b':' {
                    kind = TokenKind::Type;
                }
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: kind,
            });
            continue;
        }
        // HTML / JSX tag names after `<` or `</`
        if matches!(grammar, GrammarId::Html) && b == b'<' {
            let start = i;
            i += 1;
            if i < len && (bytes[i] == b'/' || bytes[i] == b'!') {
                i += 1;
            }
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            if i > start + 1 {
                spans.push(HighlightSpan {
                    start_byte: start,
                    end_byte: i,
                    token_kind: TokenKind::Keyword,
                });
            }
            continue;
        }
        // TOML section headers `[section]`
        if matches!(grammar, GrammarId::Toml) && b == b'[' {
            let start = i;
            while i < len && bytes[i] != b']' && bytes[i] != b'\n' {
                i += 1;
            }
            if i < len && bytes[i] == b']' {
                i += 1;
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Preprocessor,
            });
            continue;
        }
        // Numbers & hex colors (#RRGGBB in CSS/Slint)
        if b.is_ascii_digit()
            || (b == b'#'
                && matches!(grammar, GrammarId::Css | GrammarId::Slint)
                && i + 1 < len
                && bytes[i + 1].is_ascii_hexdigit())
        {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            spans.push(HighlightSpan {
                start_byte: start,
                end_byte: i,
                token_kind: TokenKind::Number,
            });
            continue;
        }
        // Identifiers / Keywords / Types / Functions
        if b.is_ascii_alphabetic() || b == b'_' || b == b'@' {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'_'
                    || (matches!(grammar, GrammarId::Css | GrammarId::Slint) && bytes[i] == b'-'))
            {
                i += 1;
            }
            let word = &source[start..i];
            let kind = classify_lex_word(grammar, word, bytes.get(i).copied());
            if kind != TokenKind::Plain {
                spans.push(HighlightSpan {
                    start_byte: start,
                    end_byte: i,
                    token_kind: kind,
                });
            }
            continue;
        }
        // Advance safely by UTF-8 char length
        let ch_len = if source.is_char_boundary(i) {
            source[i..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(1)
        } else {
            1
        };
        i += ch_len;
    }

    spans
}

fn classify_lex_word(grammar: GrammarId, word: &str, next_byte: Option<u8>) -> TokenKind {
    if word.starts_with('@') {
        return TokenKind::Preprocessor;
    }
    let is_kw = match grammar {
        GrammarId::JavaScript | GrammarId::TypeScript => matches!(
            word,
            "import"
                | "export"
                | "from"
                | "default"
                | "const"
                | "let"
                | "var"
                | "function"
                | "return"
                | "if"
                | "else"
                | "for"
                | "while"
                | "switch"
                | "case"
                | "break"
                | "continue"
                | "class"
                | "extends"
                | "implements"
                | "interface"
                | "type"
                | "enum"
                | "async"
                | "await"
                | "try"
                | "catch"
                | "finally"
                | "throw"
                | "new"
                | "typeof"
                | "as"
                | "true"
                | "false"
                | "null"
                | "undefined"
                | "readonly"
                | "public"
                | "private"
        ),
        GrammarId::Dart => matches!(
            word,
            "import"
                | "export"
                | "class"
                | "extends"
                | "implements"
                | "with"
                | "mixin"
                | "final"
                | "const"
                | "var"
                | "void"
                | "return"
                | "if"
                | "else"
                | "for"
                | "while"
                | "switch"
                | "case"
                | "break"
                | "continue"
                | "async"
                | "await"
                | "try"
                | "catch"
                | "throw"
                | "new"
                | "this"
                | "super"
                | "static"
                | "late"
                | "required"
                | "true"
                | "false"
                | "null"
        ),
        GrammarId::Slint => matches!(
            word,
            "import"
                | "from"
                | "export"
                | "component"
                | "inherits"
                | "global"
                | "in"
                | "out"
                | "in-out"
                | "property"
                | "callback"
                | "struct"
                | "enum"
                | "if"
                | "else"
                | "for"
                | "true"
                | "false"
                | "root"
                | "self"
                | "parent"
        ),
        GrammarId::Json | GrammarId::Toml => matches!(word, "true" | "false" | "null"),
        GrammarId::Css => matches!(
            word,
            "display"
                | "flex"
                | "grid"
                | "color"
                | "background"
                | "border"
                | "padding"
                | "margin"
                | "width"
                | "height"
                | "font-size"
                | "font-family"
                | "border-radius"
                | "gap"
                | "position"
                | "var"
                | "none"
                | "auto"
                | "solid"
                | "important"
        ),
        GrammarId::Html => matches!(
            word,
            "class"
                | "id"
                | "style"
                | "type"
                | "value"
                | "placeholder"
                | "href"
                | "src"
                | "required"
                | "disabled"
        ),
        _ => false,
    };
    if is_kw {
        return TokenKind::Keyword;
    }
    if next_byte == Some(b'(') {
        return TokenKind::Function;
    }
    if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && matches!(
            grammar,
            GrammarId::TypeScript | GrammarId::JavaScript | GrammarId::Dart | GrammarId::Slint
        )
    {
        return TokenKind::Type;
    }
    TokenKind::Plain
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

    #[test]
    fn lexically_highlights_tsx_html_json_slint_and_dart() {
        let tsx = "import React from \"react\";\nexport const App = () => <div>42</div>;";
        let mut hl_ts = TreeSitterHighlighter::new(GrammarId::TypeScript).expect("ts");
        let spans_ts = hl_ts.parse_full(tsx);
        assert!(has_token(&spans_ts, tsx, "import", TokenKind::Keyword));
        assert!(has_token(&spans_ts, tsx, "React", TokenKind::Type));
        assert!(has_token(&spans_ts, tsx, "\"react\"", TokenKind::String));

        let dart = "class MyForm extends StatelessWidget { final int x = 7; }";
        let mut hl_dart = TreeSitterHighlighter::new(GrammarId::Dart).expect("dart");
        let spans_dart = hl_dart.parse_full(dart);
        assert!(has_token(&spans_dart, dart, "class", TokenKind::Keyword));
        assert!(has_token(
            &spans_dart,
            dart,
            "StatelessWidget",
            TokenKind::Type
        ));
        assert!(has_token(&spans_dart, dart, "7", TokenKind::Number));

        let json = r#"{ "name": "Formix", "active": true }"#;
        let mut hl_json = TreeSitterHighlighter::new(GrammarId::Json).expect("json");
        let spans_json = hl_json.parse_full(json);
        assert!(has_token(&spans_json, json, "\"name\"", TokenKind::Type));
        assert!(has_token(
            &spans_json,
            json,
            "\"Formix\"",
            TokenKind::String
        ));
        assert!(has_token(&spans_json, json, "true", TokenKind::Keyword));

        // HTML/Svelte with multi-byte UTF-8 chars, Turkish text, em-dash, and backslash escapes must never panic
        let html_utf8 =
            "<!-- AUTO-GENERATED — Türkçe şğüöçı -->\n<div title=\"Merhaba \\ö dünya\">Örnek</div>";
        let mut hl_html = TreeSitterHighlighter::new(GrammarId::Html).expect("html");
        let spans_html = hl_html.parse_full(html_utf8);
        assert!(spans_html
            .iter()
            .any(|s| s.token_kind == TokenKind::Comment));
        assert!(spans_html
            .iter()
            .any(|s| s.token_kind == TokenKind::Keyword));
    }
}

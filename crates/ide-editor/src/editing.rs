/// Pure text-editing utilities powering modern code editor ergonomics:
/// - Multi-line indent / outdent (`Tab` / `Shift+Tab`)
/// - Move line(s) up / down (`Alt+Up` / `Alt+Down`)
/// - Duplicate line(s) (`Shift+Alt+Down`)
/// - Smart auto-closing pairs (`()`, `{}`, `[]`, `""`, `''`)
/// - Brace & indentation code-fold region detection

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoldRegion {
    /// 0-based start line index (the line containing `{` or `:`).
    pub start_line: usize,
    /// 0-based inclusive end line index.
    pub end_line: usize,
}

fn char_to_byte(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

fn byte_to_char(text: &str, byte_idx: usize) -> usize {
    let mut clamped = byte_idx.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    text[..clamped].chars().count()
}

/// Computes the 0-based inclusive line range `(first_line, last_line)` covered by `[start_char, end_char]`.
fn selected_line_range(text: &str, start_char: usize, end_char: usize) -> (usize, usize) {
    let (a, b) = if start_char <= end_char {
        (start_char, end_char)
    } else {
        (end_char, start_char)
    };
    let start_byte = char_to_byte(text, a);
    let mut end_byte = char_to_byte(text, b);
    // If selection ends cleanly at column 0 of a subsequent line, exclude that trailing line.
    if end_byte > start_byte && text[..end_byte].ends_with('\n') {
        end_byte -= 1;
    }
    let first_line = text[..start_byte].bytes().filter(|&c| c == b'\n').count();
    let last_line = text[..end_byte].bytes().filter(|&c| c == b'\n').count();
    (first_line, last_line)
}

/// Indents or outdents every line touched by the selection `[sel_start_char, sel_end_char]`.
/// Returns `(updated_text, new_sel_start_char, new_sel_end_char)`.
pub fn indent_or_outdent_lines(
    text: &str,
    sel_start_char: usize,
    sel_end_char: usize,
    tab_width: usize,
    outdent: bool,
) -> (String, usize, usize) {
    let spaces = tab_width.clamp(1, 16);
    let pad = " ".repeat(spaces);
    let (first_line, last_line) = selected_line_range(text, sel_start_char, sel_end_char);

    let mut lines: Vec<String> = text.split('\n').map(ToString::to_string).collect();
    if lines.is_empty() {
        return (text.to_string(), sel_start_char, sel_end_char);
    }
    let last = last_line.min(lines.len() - 1);

    let mut first_delta: isize = 0;
    let mut total_delta: isize = 0;

    for (idx, line) in lines.iter_mut().enumerate().take(last + 1).skip(first_line) {
        if outdent {
            let removed = if line.starts_with('\t') {
                line.remove(0);
                1usize
            } else {
                let count = line.bytes().take(spaces).take_while(|&b| b == b' ').count();
                line.drain(..count);
                count
            };
            if idx == first_line {
                first_delta = -(removed as isize);
            }
            total_delta -= removed as isize;
        } else {
            line.insert_str(0, &pad);
            if idx == first_line {
                first_delta = spaces as isize;
            }
            total_delta += spaces as isize;
        }
    }

    let updated = lines.join("\n");
    let (a, b) = if sel_start_char <= sel_end_char {
        (sel_start_char, sel_end_char)
    } else {
        (sel_end_char, sel_start_char)
    };
    let max_chars = updated.chars().count();
    let new_a = (a as isize + first_delta).clamp(0, max_chars as isize) as usize;
    let new_b = (b as isize + total_delta).clamp(new_a as isize, max_chars as isize) as usize;
    (updated, new_a, new_b)
}

/// Moves the selected line(s) up or down by one line.
/// Returns `None` if the block is already at the top or bottom boundary.
pub fn move_lines_vertical(
    text: &str,
    sel_start_char: usize,
    sel_end_char: usize,
    move_up: bool,
) -> Option<(String, usize, usize)> {
    let (first_line, last_line) = selected_line_range(text, sel_start_char, sel_end_char);
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.len() < 2 {
        return None;
    }
    let last = last_line.min(lines.len() - 1);

    let (new_first, new_last) = if move_up {
        if first_line == 0 {
            return None;
        }
        let displaced = lines.remove(first_line - 1);
        lines.insert(last, displaced);
        (first_line - 1, last - 1)
    } else {
        if last + 1 >= lines.len() {
            return None;
        }
        let displaced = lines.remove(last + 1);
        lines.insert(first_line, displaced);
        (first_line + 1, last + 1)
    };

    let updated = lines.join("\n");
    let new_start = line_start_char(&updated, new_first);
    let new_end = line_end_char(&updated, new_last);
    Some((updated, new_start, new_end))
}

/// Duplicates the selected line(s) immediately below and returns the updated text + new selection.
pub fn duplicate_lines(
    text: &str,
    sel_start_char: usize,
    sel_end_char: usize,
) -> (String, usize, usize) {
    let (first_line, last_line) = selected_line_range(text, sel_start_char, sel_end_char);
    let mut lines: Vec<String> = text.split('\n').map(ToString::to_string).collect();
    if lines.is_empty() {
        return (text.to_string(), sel_start_char, sel_end_char);
    }
    let last = last_line.min(lines.len() - 1);
    let block: Vec<String> = lines[first_line..=last].to_vec();
    let count = block.len();
    let insert_at = last + 1;
    for (offset, line) in block.into_iter().enumerate() {
        lines.insert(insert_at + offset, line);
    }
    let updated = lines.join("\n");
    let new_start = line_start_char(&updated, insert_at);
    let new_end = line_end_char(&updated, insert_at + count - 1);
    (updated, new_start, new_end)
}

fn line_start_char(text: &str, target_line: usize) -> usize {
    if target_line == 0 {
        return 0;
    }
    let mut line = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        if ch == '\n' {
            line += 1;
            if line == target_line {
                return byte_to_char(text, byte_idx + 1);
            }
        }
    }
    text.chars().count()
}

fn line_end_char(text: &str, target_line: usize) -> usize {
    let start_c = line_start_char(text, target_line);
    let start_b = char_to_byte(text, start_c);
    match text[start_b..].find('\n') {
        Some(rel) => byte_to_char(text, start_b + rel),
        None => text.chars().count(),
    }
}

/// Detects a single newly-typed opening delimiter (`(`, `{`, `[`, `"`, `'`) at `cursor_char`
/// and returns `(updated_text_with_closing_pair, cursor_char)` when auto-closing is appropriate.
pub fn auto_close_pair(prev: &str, curr: &str, cursor_char: usize) -> Option<(String, usize)> {
    let prev_chars = prev.chars().count();
    let curr_chars = curr.chars().count();
    if curr_chars != prev_chars + 1 || cursor_char == 0 || cursor_char > curr_chars {
        return None;
    }

    let typed_byte_end = char_to_byte(curr, cursor_char);
    let typed_byte_start = char_to_byte(curr, cursor_char - 1);
    let typed_ch = curr[typed_byte_start..typed_byte_end].chars().next()?;

    let closer = match typed_ch {
        '(' => ')',
        '{' => '}',
        '[' => ']',
        '"' => '"',
        '\'' => '\'',
        _ => return None,
    };

    // Only auto-close if the character immediately after the cursor is whitespace, a closer, or EOF.
    let next_ch = curr[typed_byte_end..].chars().next();
    let ok_after = match next_ch {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, ')' | '}' | ']' | ',' | ';' | ':'),
    };
    if !ok_after {
        return None;
    }

    // For quotes, avoid auto-closing right after an alphanumeric character (e.g. Rust lifetimes or contractions).
    if matches!(typed_ch, '"' | '\'') && typed_byte_start > 0 {
        let prev_ch = curr[..typed_byte_start].chars().last();
        if prev_ch.is_some_and(|c| c.is_alphanumeric() || c == '\\' || c == '&') {
            return None;
        }
    }

    let mut updated = String::with_capacity(curr.len() + closer.len_utf8());
    updated.push_str(&curr[..typed_byte_end]);
    updated.push(closer);
    updated.push_str(&curr[typed_byte_end..]);
    Some((updated, cursor_char))
}

/// Detects multi-line brace (`{ ... }`) and Python-style indentation (`:` blocks) fold regions.
pub fn detect_fold_regions(text: &str) -> Vec<FoldRegion> {
    let lines: Vec<&str> = text.lines().collect();
    let mut regions = Vec::new();

    // 1. Brace-delimited blocks (`{` .. `}`)
    let mut brace_stack: Vec<usize> = Vec::new();
    for (line_idx, line) in lines.iter().enumerate() {
        let mut in_str = false;
        let mut prev_escape = false;
        for ch in line.chars() {
            if ch == '"' && !prev_escape {
                in_str = !in_str;
            }
            prev_escape = ch == '\\' && !prev_escape;
            if in_str {
                continue;
            }
            if ch == '{' {
                brace_stack.push(line_idx);
            } else if ch == '}' {
                if let Some(start_line) = brace_stack.pop() {
                    if line_idx > start_line {
                        regions.push(FoldRegion {
                            start_line,
                            end_line: line_idx,
                        });
                    }
                }
            }
        }
    }

    // 2. Indentation blocks ending with `:` (Python-style)
    for (line_idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || !trimmed.ends_with(':') {
            continue;
        }
        let base_indent = line.len() - line.trim_start().len();
        let mut end_line = line_idx;
        for (j, next) in lines.iter().enumerate().skip(line_idx + 1) {
            let nt = next.trim();
            if nt.is_empty() {
                continue;
            }
            let indent = next.len() - next.trim_start().len();
            if indent > base_indent {
                end_line = j;
            } else {
                break;
            }
        }
        if end_line > line_idx && !regions.iter().any(|r| r.start_line == line_idx) {
            regions.push(FoldRegion {
                start_line: line_idx,
                end_line,
            });
        }
    }

    regions.sort_by_key(|r| r.start_line);
    regions
}

/// Character-indexed selection span used by multi-cursor (`Ctrl+D` / `Alt+Click`) operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiCursorSelection {
    pub start_char: usize,
    pub end_char: usize,
}

impl MultiCursorSelection {
    pub fn normalized(self) -> (usize, usize) {
        if self.start_char <= self.end_char {
            (self.start_char, self.end_char)
        } else {
            (self.end_char, self.start_char)
        }
    }
}

/// Finds the next occurrence of the primary selection (or word under cursor) in `text` that is
/// not already in `existing`, wrapping around the document (`Ctrl+D` workflow).
pub fn select_next_occurrence(
    text: &str,
    existing: &[MultiCursorSelection],
) -> Option<MultiCursorSelection> {
    let first = existing.first().copied()?;
    let (mut start_c, end_c) = first.normalized();

    // If selection is empty, expand to the identifier word under the cursor first.
    if start_c == end_c {
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return None;
        }
        let pos = start_c.min(chars.len());
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut s = pos;
        while s > 0 && is_word(chars[s - 1]) {
            s -= 1;
        }
        let mut e = pos;
        while e < chars.len() && is_word(chars[e]) {
            e += 1;
        }
        if s == e {
            return None;
        }
        return Some(MultiCursorSelection {
            start_char: s,
            end_char: e,
        });
    }

    let needle_start_b = char_to_byte(text, start_c);
    let needle_end_b = char_to_byte(text, end_c);
    let needle = &text[needle_start_b..needle_end_b];
    if needle.is_empty() {
        return None;
    }

    let last_end_c = existing
        .iter()
        .map(|s| s.normalized().1)
        .max()
        .unwrap_or(end_c);
    let search_from_b = char_to_byte(text, last_end_c);

    let already_has = |sc: usize, ec: usize| {
        existing.iter().any(|s| {
            let (a, b) = s.normalized();
            a == sc && b == ec
        })
    };

    // Search forward from the last cursor, then wrap around from 0.
    let mut candidate = None;
    let mut offset = search_from_b;
    while let Some(rel) = text[offset..].find(needle) {
        let b_start = offset + rel;
        let sc = byte_to_char(text, b_start);
        let ec = byte_to_char(text, b_start + needle.len());
        if !already_has(sc, ec) {
            candidate = Some(MultiCursorSelection {
                start_char: sc,
                end_char: ec,
            });
            break;
        }
        offset = b_start + needle.len().max(1);
    }

    if candidate.is_none() {
        offset = 0;
        while offset < search_from_b {
            let Some(rel) = text[offset..search_from_b].find(needle) else {
                break;
            };
            let b_start = offset + rel;
            let sc = byte_to_char(text, b_start);
            let ec = byte_to_char(text, b_start + needle.len());
            if !already_has(sc, ec) {
                candidate = Some(MultiCursorSelection {
                    start_char: sc,
                    end_char: ec,
                });
                break;
            }
            offset = b_start + needle.len().max(1);
        }
    }

    start_c = end_c; // silence unused warning
    let _ = start_c;
    candidate
}

/// Replaces every non-overlapping multi-cursor selection with `replacement` simultaneously,
/// returning the updated document and updated caret positions.
pub fn apply_multi_cursor_replace(
    text: &str,
    selections: &[MultiCursorSelection],
    replacement: &str,
) -> (String, Vec<MultiCursorSelection>) {
    if selections.is_empty() {
        return (text.to_string(), Vec::new());
    }
    let mut sorted: Vec<(usize, usize)> = selections.iter().map(|s| s.normalized()).collect();
    sorted.sort_by_key(|(s, _)| *s);
    sorted.dedup();

    let mut out = text.to_string();
    for &(sc, ec) in sorted.iter().rev() {
        let sb = char_to_byte(&out, sc);
        let eb = char_to_byte(&out, ec);
        out.replace_range(sb..eb, replacement);
    }

    let rep_len = replacement.chars().count() as isize;
    let mut shift: isize = 0;
    let mut updated = Vec::with_capacity(sorted.len());
    for (sc, ec) in sorted {
        let old_len = (ec - sc) as isize;
        let new_start = (sc as isize + shift).max(0) as usize;
        let new_end = (new_start as isize + rep_len).max(0) as usize;
        updated.push(MultiCursorSelection {
            start_char: new_end,
            end_char: new_end,
        });
        shift += rep_len - old_len;
    }

    (out, updated)
}

/// Returns the standard single-line comment prefix for a file extension.
pub fn comment_prefix_for_extension(ext: &str) -> &'static str {
    match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "py" | "toml" | "yaml" | "yml" | "sh" | "bash" | "zsh" | "rb" => "#",
        "sql" | "lua" | "hs" => "--",
        _ => "//",
    }
}

/// Toggles line comments (`Ctrl+/`) across every line touched by `[sel_start_char, sel_end_char]`.
/// Returns `(updated_text, new_sel_start_char, new_sel_end_char)`.
pub fn toggle_line_comments(
    text: &str,
    sel_start_char: usize,
    sel_end_char: usize,
    prefix: &str,
) -> (String, usize, usize) {
    let has_trailing_nl = text.ends_with('\n');
    let mut lines: Vec<String> = text.lines().map(ToString::to_string).collect();
    if lines.is_empty() {
        return (format!("{prefix} "), 0, prefix.chars().count() + 1);
    }

    let (first, last) = selected_line_range(text, sel_start_char, sel_end_char);
    let last = last.min(lines.len() - 1);
    let first = first.min(last);

    let all_commented = (first..=last)
        .filter(|&i| !lines[i].trim().is_empty())
        .all(|i| lines[i].trim_start().starts_with(prefix));

    let prefix_space = format!("{prefix} ");
    for line in lines.iter_mut().take(last + 1).skip(first) {
        if line.trim().is_empty() {
            continue;
        }
        let indent_len = line.len() - line.trim_start().len();
        if all_commented {
            let trimmed = &line[indent_len..];
            if let Some(rest) = trimmed.strip_prefix(&prefix_space) {
                *line = format!("{}{rest}", &line[..indent_len]);
            } else if let Some(rest) = trimmed.strip_prefix(prefix) {
                *line = format!("{}{rest}", &line[..indent_len]);
            }
        } else {
            *line = format!(
                "{}{prefix_space}{}",
                &line[..indent_len],
                &line[indent_len..]
            );
        }
    }

    let mut out = lines.join("\n");
    if has_trailing_nl {
        out.push('\n');
    }
    let start_char = line_col_to_char_index(&out, first + 1, 1);
    let end_line_len = lines[last].chars().count();
    let end_char = line_col_to_char_index(&out, last + 1, end_line_len + 1);
    (out, start_char, end_char)
}

/// Converts a 1-based `(line, col)` coordinate to a 0-based char index in `text`.
pub fn line_col_to_char_index(text: &str, line_1: usize, col_1: usize) -> usize {
    let target_line = line_1.saturating_sub(1);
    let target_col = col_1.saturating_sub(1);
    let mut cur_line = 0usize;
    let mut cur_col = 0usize;
    for (idx, ch) in text.chars().enumerate() {
        if cur_line == target_line && cur_col == target_col {
            return idx;
        }
        if ch == '\n' {
            if cur_line == target_line {
                return idx;
            }
            cur_line += 1;
            cur_col = 0;
        } else {
            cur_col += 1;
        }
    }
    text.chars().count()
}

/// Lightweight outline symbol for `Ctrl+Shift+O` Go to Symbol across Rust, C/C++, C#, Python, TS/JS, Dart, Slint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: &'static str,
    pub line_1: usize,
}

/// Extracts top-level and member declarations (`fn`, `struct`, `enum`, `trait`, `impl`, `class`, `def`, `interface`, `component`, `function`) with 1-based line numbers.
pub fn extract_document_symbols(text: &str) -> Vec<DocumentSymbol> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with('#')
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            continue;
        }
        let line_1 = idx + 1;
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        for (ti, &tok) in tokens.iter().enumerate() {
            let kind = match tok {
                "fn" | "def" | "function" => Some("fn"),
                "struct" => Some("struct"),
                "enum" => Some("enum"),
                "trait" | "interface" => Some("interface"),
                "class" | "component" => Some("class"),
                "impl" => Some("impl"),
                _ => None,
            };
            if let Some(k) = kind {
                if let Some(&next) = tokens.get(ti + 1) {
                    let clean: String = next
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                        .collect();
                    if !clean.is_empty() && clean != "for" {
                        out.push(DocumentSymbol {
                            name: clean,
                            kind: k,
                            line_1,
                        });
                        break;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_and_outdents_multiple_lines() {
        let src = "fn main() {\nlet x = 1;\nlet y = 2;\n}";
        let start = src.find("let x").unwrap();
        let end = src.find("let y").unwrap() + 5;
        let (indented, ns, ne) = indent_or_outdent_lines(src, start, end, 4, false);
        assert_eq!(indented, "fn main() {\n    let x = 1;\n    let y = 2;\n}");
        let (outdented, _, _) = indent_or_outdent_lines(&indented, ns, ne, 4, true);
        assert_eq!(outdented, src);
    }

    #[test]
    fn moves_and_duplicates_lines_cleanly() {
        let src = "line1\nline2\nline3";
        let (moved_up, _, _) = move_lines_vertical(src, 6, 11, true).expect("move up");
        assert_eq!(moved_up, "line2\nline1\nline3");

        let (moved_down, _, _) = move_lines_vertical(&moved_up, 0, 5, false).expect("move down");
        assert_eq!(moved_down, src);

        let (dup, _, _) = duplicate_lines(src, 6, 11);
        assert_eq!(dup, "line1\nline2\nline2\nline3");
    }

    #[test]
    fn auto_closes_brackets_and_quotes_safely() {
        let (closed, cur) = auto_close_pair("fn foo", "fn foo(", 7).expect("auto close paren");
        assert_eq!(closed, "fn foo()");
        assert_eq!(cur, 7);

        // Should NOT auto-close inside a Rust lifetime like `&'a`
        assert!(auto_close_pair("fn f(x: &", "fn f(x: &'", 10).is_none());
    }

    #[test]
    fn detects_brace_and_python_fold_regions() {
        let rust_src = "fn main() {\n    if true {\n        println!(\"hi\");\n    }\n}\n";
        let regions = detect_fold_regions(rust_src);
        assert!(regions.contains(&FoldRegion {
            start_line: 0,
            end_line: 4
        }));
        assert!(regions.contains(&FoldRegion {
            start_line: 1,
            end_line: 3
        }));

        let py_src = "def hello():\n    x = 1\n    return x\n";
        let py_regions = detect_fold_regions(py_src);
        assert_eq!(
            py_regions,
            vec![FoldRegion {
                start_line: 0,
                end_line: 2
            }]
        );
    }

    #[test]
    fn multi_cursor_select_next_and_replace_all_occurrences() {
        let src = "let foo = 1;\nlet bar = foo + foo;";
        let first = select_next_occurrence(
            src,
            &[MultiCursorSelection {
                start_char: 5,
                end_char: 5,
            }],
        )
        .expect("expand word foo");
        assert_eq!(&src[first.start_char..first.end_char], "foo");

        let second = select_next_occurrence(src, &[first]).expect("second foo");
        let third = select_next_occurrence(src, &[first, second]).expect("third foo");
        assert!(select_next_occurrence(src, &[first, second, third]).is_none());

        let (updated, _) = apply_multi_cursor_replace(src, &[first, second, third], "baz");
        assert_eq!(updated, "let baz = 1;\nlet bar = baz + baz;");
    }

    #[test]
    fn toggles_line_comments_jumps_to_line_col_and_extracts_symbols() {
        assert_eq!(comment_prefix_for_extension("rs"), "//");
        assert_eq!(comment_prefix_for_extension("py"), "#");
        assert_eq!(comment_prefix_for_extension("toml"), "#");
        assert_eq!(comment_prefix_for_extension("html"), "//");

        let src = "    let a = 1;\n    let b = 2;\n";
        let (commented, s, e) = toggle_line_comments(src, 4, 24, "//");
        assert_eq!(commented, "    // let a = 1;\n    // let b = 2;\n");
        let (uncommented, _, _) = toggle_line_comments(&commented, s, e, "//");
        assert_eq!(uncommented, src);

        let pos = line_col_to_char_index("alpha\nbeta\ngamma", 2, 3);
        assert_eq!(pos, 8); // 'b'(6), 'e'(7), 't'(8)

        let code =
            "pub struct App {\n}\npub fn run_main() {}\nclass Demo {}\ndef helper():\n    pass\n";
        let syms = extract_document_symbols(code);
        assert!(syms.iter().any(|s| s.name == "App" && s.line_1 == 1));
        assert!(syms.iter().any(|s| s.name == "run_main" && s.line_1 == 3));
        assert!(syms.iter().any(|s| s.name == "Demo" && s.line_1 == 4));
        assert!(syms.iter().any(|s| s.name == "helper" && s.line_1 == 5));
    }
}

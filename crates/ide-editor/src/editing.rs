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
    let clamped = byte_idx.min(text.len());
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
}

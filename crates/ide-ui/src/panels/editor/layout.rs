//! Syntax-highlighted `LayoutJob` builder, breadcrumb formatter & text span utilities.

use super::*;

/// Formats a file path as clickable breadcrumbs relative to `workspace_root`
/// (e.g. `Formix > crates > ide-ui > src > app.rs`).
pub fn format_breadcrumbs(path: Option<&Path>, workspace_root: &Path, lang: UiLanguage) -> String {
    let Some(path) = path else {
        return lang.t("Unsaved Buffer", "Kaydedilmemiş Tampon").to_string();
    };
    let root_name = workspace_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| lang.t("Workspace", "Çalışma Alanı"));
    if let Ok(rel) = path.strip_prefix(workspace_root) {
        let mut parts = vec![root_name.to_string()];
        for comp in rel.components() {
            let s = comp.as_os_str().to_string_lossy();
            if !s.is_empty() {
                parts.push(s.into_owned());
            }
        }
        return parts.join(" > ");
    }
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .filter(|s| !s.is_empty() && s != "/" && s != "\\")
        .collect::<Vec<_>>()
        .join(" > ")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_highlighted_layout_job(
    text: &str,
    spans: &[HighlightSpan],
    diagnostics: &[Diagnostic],
    paused_line: Option<u32>,
    font_size: f32,
    syntax: &SyntaxPalette,
    err_color: Color32,
    warn_color: Color32,
    info_color: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font_id = FontId::monospace(font_size);

    if text.is_empty() {
        return job;
    }

    let paused_byte_range = paused_line.and_then(|line_1| line_byte_range(text, line_1));
    let paused_bg = Color32::from_rgba_unmultiplied(235, 190, 64, 65);

    // Precompute diagnostic byte spans with severity colors.
    let diag_ranges: Vec<(usize, usize, Color32)> = diagnostics
        .iter()
        .map(|d| {
            let (s, e) = diagnostic_byte_span(text, d);
            let col = match d.severity {
                DiagnosticSeverity::Error => err_color,
                DiagnosticSeverity::Warning => warn_color,
                DiagnosticSeverity::Information | DiagnosticSeverity::Hint => info_color,
            };
            (s, e, col)
        })
        .collect();

    // Collect boundary cut points from highlight spans, diagnostics, and active paused line.
    let mut cuts = Vec::with_capacity(spans.len() * 2 + diag_ranges.len() * 2 + 4);
    cuts.push(0usize);
    cuts.push(text.len());

    if let Some((ps, pe)) = paused_byte_range {
        cuts.push(clamp_char_boundary(text, ps));
        cuts.push(clamp_char_boundary(text, pe));
    }

    for span in spans {
        let s = clamp_char_boundary(text, span.start_byte);
        let e = clamp_char_boundary(text, span.end_byte);
        if s < e {
            cuts.push(s);
            cuts.push(e);
        }
    }
    for &(s, e, _) in &diag_ranges {
        let s = clamp_char_boundary(text, s);
        let e = clamp_char_boundary(text, e);
        if s < e {
            cuts.push(s);
            cuts.push(e);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();

    let mut span_cursor = 0usize;
    for pair in cuts.windows(2) {
        let start = pair[0];
        let end = pair[1];
        if start >= end {
            continue;
        }

        while span_cursor < spans.len() && spans[span_cursor].end_byte <= start {
            span_cursor += 1;
        }

        let token_kind = spans
            .get(span_cursor)
            .filter(|sp| sp.start_byte <= start && sp.end_byte >= end)
            .map(|sp| sp.token_kind)
            .unwrap_or(TokenKind::Plain);

        let underline = diag_ranges
            .iter()
            .find(|&&(ds, de, _)| ds <= start && de >= end)
            .map(|&(_, _, col)| Stroke::new(1.5_f32, col))
            .unwrap_or(Stroke::NONE);

        let background = paused_byte_range
            .filter(|&(ps, pe)| ps <= start && pe >= end)
            .map(|_| paused_bg)
            .unwrap_or(Color32::TRANSPARENT);

        let fg = token_color(token_kind, syntax);
        job.append(
            &text[start..end],
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: fg,
                background,
                underline,
                ..Default::default()
            },
        );
    }

    job
}

pub(super) fn line_byte_range(text: &str, line_1: u32) -> Option<(usize, usize)> {
    if line_1 == 0 {
        return None;
    }
    let target = (line_1 - 1) as usize;
    let mut cur_line = 0usize;
    let mut start = 0usize;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' {
            if cur_line == target {
                return Some((start, idx));
            }
            cur_line += 1;
            start = idx + 1;
        }
    }
    if cur_line == target {
        Some((start, text.len()))
    } else {
        None
    }
}

pub(super) fn diagnostic_byte_span(text: &str, diag: &Diagnostic) -> (usize, usize) {
    let start = clamp_char_boundary(text, lsp_to_utf8_offset(text, diag.range.start));
    let mut end = clamp_char_boundary(text, lsp_to_utf8_offset(text, diag.range.end));

    if end <= start && start < text.len() {
        // Expand zero-width diagnostic to the next token/character on the same line.
        let mut iter = text[start..].char_indices();
        if let Some((_, first_ch)) = iter.next() {
            if first_ch == '\n' {
                end = start;
            } else {
                end = start + first_ch.len_utf8();
                for (rel, ch) in iter {
                    if ch.is_alphanumeric() || ch == '_' {
                        end = start + rel + ch.len_utf8();
                    } else {
                        break;
                    }
                }
            }
        }
    }

    (start, end.max(start))
}

fn clamp_char_boundary(text: &str, byte_idx: usize) -> usize {
    let mut idx = byte_idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub(super) fn apply_completion_to_text(
    text: &mut String,
    cursor_char_idx: usize,
    insert: &str,
) -> usize {
    let byte_pos = char_index_to_utf8_offset(text, cursor_char_idx);
    let prefix = &text[..byte_pos];

    // Replace any partially typed identifier immediately before the cursor.
    let mut replace_start = byte_pos;
    for (idx, ch) in prefix.char_indices().rev() {
        if ch.is_alphanumeric() || ch == '_' {
            replace_start = idx;
        } else {
            break;
        }
    }

    text.replace_range(replace_start..byte_pos, insert);
    utf8_offset_to_char_index(text, replace_start + insert.len())
}

fn token_color(kind: TokenKind, syntax: &SyntaxPalette) -> Color32 {
    let rgb = match kind {
        TokenKind::Plain => syntax.plain,
        TokenKind::Keyword => syntax.keyword,
        TokenKind::Type => syntax.type_name,
        TokenKind::Function => syntax.function,
        TokenKind::String => syntax.string,
        TokenKind::Number => syntax.number,
        TokenKind::Comment => syntax.comment,
        TokenKind::Operator => syntax.operator,
        TokenKind::Preprocessor => syntax.preprocessor,
        TokenKind::Punctuation => syntax.punctuation,
    };
    color32(rgb)
}

pub(super) fn color32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn finds_and_replaces_case_insensitive_and_regex() {
        let src = "Hello world, hello Rust, HELLO Formix!";
        let ci = find_matches(src, "hello", false, false).expect("ci find");
        assert_eq!(ci.len(), 3);

        let cs = find_matches(src, "hello", true, false).expect("cs find");
        assert_eq!(cs.len(), 1);
        assert_eq!(&src[cs[0].0..cs[0].1], "hello");

        let rx = find_matches(src, r"H\w+", true, true).expect("regex find");
        assert_eq!(rx.len(), 2);

        let (replaced, count) =
            replace_all_matches(src, "hello", "Hi", false, false).expect("replace all");
        assert_eq!(count, 3);
        assert_eq!(replaced, "Hi world, Hi Rust, Hi Formix!");
    }
}

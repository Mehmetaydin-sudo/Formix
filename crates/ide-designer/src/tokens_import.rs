//! Design-system token importer supporting:
//! - CSS Custom Properties (`:root { --primary: #3B82F6; --border-radius: 8px; ... }`)
//! - W3C Design Tokens Community Group (DTCG) & Figma Tokens Studio JSON (`$value` / `value`)

use crate::error::DesignerError;
use crate::schema::DesignTokens;
use serde_json::Value;

/// Auto-detects CSS Custom Properties or W3C/Figma Design Tokens JSON and merges recognized
/// tokens onto `base`. Returns `(updated_tokens, detected_format, updated_count)`.
pub fn import_tokens_auto(
    raw: &str,
    base: &DesignTokens,
) -> Result<(DesignTokens, &'static str, usize), DesignerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DesignerError::InvalidTokens(
            "Token source is empty".to_string(),
        ));
    }

    if trimmed.starts_with('{') {
        let (tokens, count) = import_tokens_from_json(trimmed, base)?;
        Ok((tokens, "Design Tokens JSON", count))
    } else {
        let (tokens, count) = import_tokens_from_css(trimmed, base);
        if count == 0 {
            return Err(DesignerError::InvalidTokens(
                "No recognized CSS custom properties (--primary, --surface, --radius, etc.) found"
                    .to_string(),
            ));
        }
        Ok((tokens, "CSS Variables", count))
    }
}

/// Parses CSS custom properties (`--name: value;`) and applies recognized tokens onto `base`.
pub fn import_tokens_from_css(raw: &str, base: &DesignTokens) -> (DesignTokens, usize) {
    let mut tokens = base.clone();
    let mut updated = 0usize;

    // Strip /* ... */ block comments first.
    let cleaned = strip_css_comments(raw);
    for segment in cleaned.split([';', '{', '}']) {
        let line = segment.trim();
        let Some(rest) = line.strip_prefix("--") else {
            continue;
        };
        let Some((name, val)) = rest.split_once(':') else {
            continue;
        };
        if apply_named_token(&mut tokens, name.trim(), val.trim()) {
            updated += 1;
        }
    }

    (tokens, updated)
}

/// Parses W3C DTCG / Figma Tokens Studio JSON and applies recognized tokens onto `base`.
pub fn import_tokens_from_json(
    raw: &str,
    base: &DesignTokens,
) -> Result<(DesignTokens, usize), DesignerError> {
    let value: Value = serde_json::from_str(raw)?;
    let mut tokens = base.clone();
    let mut updated = 0usize;
    let mut path = Vec::new();
    walk_json_tokens(&value, &mut path, &mut tokens, &mut updated);
    Ok((tokens, updated))
}

fn walk_json_tokens(
    val: &Value,
    path: &mut Vec<String>,
    tokens: &mut DesignTokens,
    updated: &mut usize,
) {
    let Some(obj) = val.as_object() else {
        return;
    };

    // DTCG `$value` or Tokens Studio `value` leaf node.
    if let Some(leaf) = obj.get("$value").or_else(|| obj.get("value")) {
        let key = path.join("-");
        if let Some(raw_str) = json_leaf_to_string(leaf) {
            if apply_named_token(tokens, &key, &raw_str) {
                *updated += 1;
            }
        }
        return;
    }

    for (k, v) in obj {
        if k.starts_with('$') {
            continue;
        }
        if v.is_object() {
            path.push(k.clone());
            walk_json_tokens(v, path, tokens, updated);
            path.pop();
        } else if let Some(raw_str) = json_leaf_to_string(v) {
            path.push(k.clone());
            let key = path.join("-");
            if apply_named_token(tokens, &key, &raw_str) {
                *updated += 1;
            }
            path.pop();
        }
    }
}

fn json_leaf_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn strip_outer_quotes(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

fn apply_named_token(tokens: &mut DesignTokens, raw_key: &str, raw_val: &str) -> bool {
    let key = raw_key.to_ascii_lowercase().replace(['_', '.', ' '], "-");
    let val = strip_outer_quotes(raw_val);

    if key.contains("primary") || key.contains("brand") {
        if let Some(rgb) = parse_css_color(val) {
            tokens.primary_color = rgb;
            return true;
        }
    } else if key.contains("surface")
        || key.contains("background")
        || key == "bg"
        || key.ends_with("-bg")
    {
        if let Some(rgb) = parse_css_color(val) {
            tokens.surface_color = rgb;
            return true;
        }
    } else if key.contains("danger") || key.contains("error") || key.contains("destructive") {
        if let Some(rgb) = parse_css_color(val) {
            tokens.danger_color = rgb;
            return true;
        }
    } else if key.contains("accent") || key.contains("secondary") || key.contains("success") {
        if let Some(rgb) = parse_css_color(val) {
            tokens.accent_color = rgb;
            return true;
        }
    } else if key.contains("text") || key.contains("foreground") || key == "fg" {
        if let Some(rgb) = parse_css_color(val) {
            tokens.text_color = rgb;
            return true;
        }
    } else if key.contains("radius") {
        if let Some(px) = parse_px_number(val) {
            tokens.border_radius = px.clamp(0.0, 32.0);
            return true;
        }
    } else if key.contains("spacing") || key.contains("space") || key.contains("gap") {
        if let Some(px) = parse_px_number(val) {
            tokens.spacing_unit = px.clamp(2.0, 48.0);
            return true;
        }
    } else if key.contains("font-size") || key.contains("fontsize") {
        if let Some(px) = parse_px_number(val) {
            tokens.font_size_base = px.clamp(10.0, 28.0);
            return true;
        }
    } else if (key.contains("font-family") || key.contains("fontfamily") || key == "font")
        && !val.is_empty()
    {
        tokens.font_family = val.to_string();
        return true;
    }
    false
}

/// Parses `#RGB`, `#RRGGBB`, `#RRGGBBAA`, or `rgb(r, g, b)` into `[u8; 3]`.
pub fn parse_css_color(raw: &str) -> Option<[u8; 3]> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some([r, g, b])
            }
            6 | 8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some([r, g, b])
            }
            _ => None,
        };
    }
    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .or_else(|| lower.strip_prefix("rgba("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner
            .split([',', ' ', '/'])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() >= 3 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            return Some([r, g, b]);
        }
    }
    None
}

fn parse_px_number(raw: &str) -> Option<f32> {
    let lower = raw.trim().to_ascii_lowercase();
    if let Some(rem) = lower.strip_suffix("rem") {
        return rem.trim().parse::<f32>().ok().map(|v| v * 16.0);
    }
    let num = lower.strip_suffix("px").unwrap_or(&lower).trim();
    num.parse::<f32>().ok()
}

fn strip_css_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("*/") {
            rest = &after[end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_css_custom_properties_with_hex_rgb_rem_and_comments() {
        let css = r#"
            /* Brand theme */
            :root {
                --color-primary: #3B82F6;
                --bg-surface: rgb(15, 23, 42);
                --text-foreground: #F8FAFC;
                --accent-color: #10b981;
                --danger-color: #f43;
                --border-radius: 0.75rem;
                --spacing-unit: 10px;
                --font-size-base: 15px;
                --font-family: "Plus Jakarta Sans", sans-serif;
            }
        "#;
        let (tokens, fmt, count) =
            import_tokens_auto(css, &DesignTokens::default()).expect("css import");
        assert_eq!(fmt, "CSS Variables");
        assert_eq!(count, 9);
        assert_eq!(tokens.primary_color, [59, 130, 246]);
        assert_eq!(tokens.surface_color, [15, 23, 42]);
        assert_eq!(tokens.text_color, [248, 250, 252]);
        assert_eq!(tokens.accent_color, [16, 185, 129]);
        assert_eq!(tokens.danger_color, [255, 68, 51]);
        assert!((tokens.border_radius - 12.0).abs() < 0.01);
        assert!((tokens.spacing_unit - 10.0).abs() < 0.01);
        assert!((tokens.font_size_base - 15.0).abs() < 0.01);
        assert_eq!(tokens.font_family, "\"Plus Jakarta Sans\", sans-serif");
    }

    #[test]
    fn imports_w3c_dtcg_and_figma_tokens_studio_json() {
        let json = r##"{
            "color": {
                "brand": { "$type": "color", "$value": "#7C3AED" },
                "surface": { "value": "#0F172A" },
                "error": { "$value": "#DC2626" }
            },
            "radius": { "md": { "$value": "10px" } },
            "spacing": { "base": { "$value": 14 } },
            "typography": { "fontFamily": { "$value": "Geist Sans" } }
        }"##;
        let (tokens, fmt, count) =
            import_tokens_auto(json, &DesignTokens::default()).expect("json import");
        assert_eq!(fmt, "Design Tokens JSON");
        assert_eq!(count, 6);
        assert_eq!(tokens.primary_color, [124, 58, 237]);
        assert_eq!(tokens.surface_color, [15, 23, 42]);
        assert_eq!(tokens.danger_color, [220, 38, 38]);
        assert!((tokens.border_radius - 10.0).abs() < 0.01);
        assert!((tokens.spacing_unit - 14.0).abs() < 0.01);
        assert_eq!(tokens.font_family, "Geist Sans");
    }

    #[test]
    fn rejects_empty_or_unrecognized_token_sources() {
        assert!(import_tokens_auto("   ", &DesignTokens::default()).is_err());
        assert!(import_tokens_auto("body { color: red; }", &DesignTokens::default()).is_err());
        // Multi-byte UTF-8 3-byte / 6-byte strings after '#' must never panic
        assert_eq!(parse_css_color("#öa"), None);
        assert_eq!(parse_css_color("#şğü"), None);
    }
}

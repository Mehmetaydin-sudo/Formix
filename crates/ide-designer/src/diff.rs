//! Semantic visual diff engine for comparing two `.uidesign.json` `FormDesign` snapshots.

use crate::schema::{FormDesign, WidgetNode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormDiffKind {
    Added,
    Removed,
    Moved,
    Resized,
    Modified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormDiffEntry {
    pub kind: FormDiffKind,
    pub widget_id: String,
    pub widget_type: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormDiffReport {
    pub old_form: String,
    pub new_form: String,
    pub tokens_changed: bool,
    pub entries: Vec<FormDiffEntry>,
}

impl FormDiffReport {
    pub fn is_empty(&self) -> bool {
        !self.tokens_changed && self.entries.is_empty()
    }

    pub fn format_text(&self) -> String {
        if self.is_empty() {
            return format!(
                "No visual differences between '{}' and '{}'.",
                self.old_form, self.new_form
            );
        }
        let mut lines = vec![format!(
            "Formix Visual Diff: '{}' -> '{}' ({} change(s))",
            self.old_form,
            self.new_form,
            self.entries.len() + usize::from(self.tokens_changed)
        )];
        if self.tokens_changed {
            lines.push("  [~] DesignTokens updated".to_string());
        }
        for e in &self.entries {
            let tag = match e.kind {
                FormDiffKind::Added => "+",
                FormDiffKind::Removed => "-",
                FormDiffKind::Moved => ">",
                FormDiffKind::Resized => "#",
                FormDiffKind::Modified => "~",
            };
            lines.push(format!(
                "  [{tag}] {} ({}): {}",
                e.widget_id, e.widget_type, e.summary
            ));
        }
        lines.join("\n")
    }
}

/// Computes a semantic diff between `old` and `new` `FormDesign` trees.
pub fn diff_form_designs(old: &FormDesign, new: &FormDesign) -> FormDiffReport {
    let mut old_map = BTreeMap::new();
    let mut new_map = BTreeMap::new();
    collect_nodes(&old.root, &mut old_map);
    collect_nodes(&new.root, &mut new_map);

    let mut entries = Vec::new();

    for (id, n) in &new_map {
        if !old_map.contains_key(id) {
            entries.push(FormDiffEntry {
                kind: FormDiffKind::Added,
                widget_id: id.clone(),
                widget_type: format!("{:?}", n.kind),
                summary: format!(
                    "added at ({:.0}, {:.0}) [{:.0}x{:.0}]",
                    n.x, n.y, n.width, n.height
                ),
            });
        }
    }

    for (id, o) in &old_map {
        if !new_map.contains_key(id) {
            entries.push(FormDiffEntry {
                kind: FormDiffKind::Removed,
                widget_id: id.clone(),
                widget_type: format!("{:?}", o.kind),
                summary: format!("removed (was {:?})", o.kind),
            });
        }
    }

    for (id, o) in &old_map {
        let Some(n) = new_map.get(id) else {
            continue;
        };
        if (o.x - n.x).abs() > 0.5 || (o.y - n.y).abs() > 0.5 {
            entries.push(FormDiffEntry {
                kind: FormDiffKind::Moved,
                widget_id: id.clone(),
                widget_type: format!("{:?}", n.kind),
                summary: format!("({:.0},{:.0}) -> ({:.0},{:.0})", o.x, o.y, n.x, n.y),
            });
        }
        if (o.width - n.width).abs() > 0.5 || (o.height - n.height).abs() > 0.5 {
            entries.push(FormDiffEntry {
                kind: FormDiffKind::Resized,
                widget_id: id.clone(),
                widget_type: format!("{:?}", n.kind),
                summary: format!(
                    "{:.0}x{:.0} -> {:.0}x{:.0}",
                    o.width, o.height, n.width, n.height
                ),
            });
        }
        let mut changes = Vec::new();
        if o.text != n.text {
            changes.push(format!("text: '{}' -> '{}'", o.text, n.text));
        }
        if o.placeholder != n.placeholder {
            changes.push(format!(
                "placeholder: '{}' -> '{}'",
                o.placeholder, n.placeholder
            ));
        }
        if o.bind_field != n.bind_field {
            changes.push(format!(
                "bind_field: '{}' -> '{}'",
                o.bind_field, n.bind_field
            ));
        }
        if o.navigate_to != n.navigate_to {
            changes.push(format!(
                "navigate_to: '{}' -> '{}'",
                o.navigate_to, n.navigate_to
            ));
        }
        if o.events != n.events {
            changes.push("events changed".to_string());
        }
        if o.style != n.style {
            changes.push("style changed".to_string());
        }
        if !changes.is_empty() {
            entries.push(FormDiffEntry {
                kind: FormDiffKind::Modified,
                widget_id: id.clone(),
                widget_type: format!("{:?}", n.kind),
                summary: changes.join(", "),
            });
        }
    }

    FormDiffReport {
        old_form: old.name.clone(),
        new_form: new.name.clone(),
        tokens_changed: old.tokens != new.tokens,
        entries,
    }
}

fn collect_nodes<'a>(node: &'a WidgetNode, out: &mut BTreeMap<String, &'a WidgetNode>) {
    out.insert(node.id.clone(), node);
    for child in &node.children {
        collect_nodes(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{DesignTokens, WidgetKind};

    #[test]
    fn detects_added_removed_moved_resized_modified_and_token_changes() {
        let mut old = FormDesign::new_empty("V1");
        let mut btn = WidgetNode::new("btn_ok", WidgetKind::Button, 10.0, 10.0);
        btn.text = "OK".into();
        let old_lbl = WidgetNode::new("lbl_old", WidgetKind::Label, 10.0, 60.0);
        old.root.children.push(btn);
        old.root.children.push(old_lbl);

        let mut new = old.clone();
        new.name = "V2".into();
        new.tokens = DesignTokens::light_preset();
        new.root.children.remove(1); // remove lbl_old
        new.root.children[0].x = 40.0;
        new.root.children[0].width = 200.0;
        new.root.children[0].text = "Continue".into();
        new.root.children.push(WidgetNode::new(
            "chk_new",
            WidgetKind::CheckBox,
            10.0,
            100.0,
        ));

        let report = diff_form_designs(&old, &new);
        assert!(report.tokens_changed);
        assert!(report
            .entries
            .iter()
            .any(|e| e.kind == FormDiffKind::Added && e.widget_id == "chk_new"));
        assert!(report
            .entries
            .iter()
            .any(|e| e.kind == FormDiffKind::Removed && e.widget_id == "lbl_old"));
        assert!(report
            .entries
            .iter()
            .any(|e| e.kind == FormDiffKind::Moved && e.widget_id == "btn_ok"));
        assert!(report
            .entries
            .iter()
            .any(|e| e.kind == FormDiffKind::Resized && e.widget_id == "btn_ok"));
        assert!(report
            .entries
            .iter()
            .any(|e| e.kind == FormDiffKind::Modified && e.widget_id == "btn_ok"));
        assert!(report.format_text().contains("Formix Visual Diff"));
    }
}

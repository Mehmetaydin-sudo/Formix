//! Multi-form navigation flow graph builder for `navigate_to` route visualization and validation.

use crate::schema::{FormDesign, WidgetNode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormGraphNode {
    pub form_name: String,
    pub file_stem: String,
    pub path: PathBuf,
    pub widget_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormGraphEdge {
    pub from_form: String,
    pub via_widget_id: String,
    pub target_route: String,
    pub resolved_form: Option<String>,
    pub is_modal: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationGraph {
    pub nodes: Vec<FormGraphNode>,
    pub edges: Vec<FormGraphEdge>,
}

impl NavigationGraph {
    pub fn broken_edges(&self) -> Vec<&FormGraphEdge> {
        self.edges
            .iter()
            .filter(|e| e.resolved_form.is_none())
            .collect()
    }

    pub fn format_text(&self) -> String {
        let mut lines = vec![format!(
            "Formix Navigation Graph ({} form(s), {} route(s))",
            self.nodes.len(),
            self.edges.len()
        )];
        for n in &self.nodes {
            lines.push(format!(
                "  [Form] {} ({} widgets) — {}",
                n.form_name,
                n.widget_count,
                n.path.display()
            ));
        }
        for e in &self.edges {
            let arrow = if e.is_modal { "==(modal)=>" } else { "-->" };
            let status = match &e.resolved_form {
                Some(target) => format!("{target} [OK]"),
                None => format!("{} [UNRESOLVED]", e.target_route),
            };
            lines.push(format!(
                "  {} [{}] {arrow} {status}",
                e.from_form, e.via_widget_id
            ));
        }
        lines.join("\n")
    }
}

/// Builds a directed multi-form navigation graph across all loaded workspace forms.
pub fn build_navigation_graph(forms: &[(PathBuf, FormDesign)]) -> NavigationGraph {
    let mut nodes = Vec::with_capacity(forms.len());
    for (path, design) in forms {
        let stem = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|n| {
                n.strip_suffix(".uidesign.json")
                    .or_else(|| n.strip_suffix(".UIDESIGN.JSON"))
                    .unwrap_or(n)
                    .to_string()
            })
            .unwrap_or_else(|| design.name.clone());
        nodes.push(FormGraphNode {
            form_name: design.name.clone(),
            file_stem: stem,
            path: path.clone(),
            widget_count: count_widgets(&design.root),
        });
    }

    let mut edges = Vec::new();
    for (_, design) in forms {
        let mut routes = Vec::new();
        collect_routes(&design.root, &mut routes);
        for (widget_id, raw_route) in routes {
            let trimmed = raw_route.trim();
            let (is_modal, clean_route) = match trimmed.strip_prefix("modal:") {
                Some(r) => (true, r.trim()),
                None => (false, trimmed),
            };
            let needle = clean_route
                .trim_end_matches(".uidesign.json")
                .to_ascii_lowercase();
            let resolved = nodes
                .iter()
                .find(|n| {
                    n.file_stem.to_ascii_lowercase() == needle
                        || n.form_name.to_ascii_lowercase() == needle
                })
                .map(|n| n.form_name.clone());
            edges.push(FormGraphEdge {
                from_form: design.name.clone(),
                via_widget_id: widget_id,
                target_route: trimmed.to_string(),
                resolved_form: resolved,
                is_modal,
            });
        }
    }

    NavigationGraph { nodes, edges }
}

fn count_widgets(node: &WidgetNode) -> usize {
    1 + node.children.iter().map(count_widgets).sum::<usize>()
}

fn collect_routes(node: &WidgetNode, out: &mut Vec<(String, String)>) {
    if !node.navigate_to.trim().is_empty() {
        out.push((node.id.clone(), node.navigate_to.clone()));
    }
    for child in &node.children {
        collect_routes(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::WidgetKind;

    #[test]
    fn builds_graph_and_flags_unresolved_routes() {
        let mut main_f = FormDesign::new_empty("MainForm");
        let mut b1 = WidgetNode::new("btn_settings", WidgetKind::Button, 10.0, 10.0);
        b1.navigate_to = "SettingsForm".into();
        let mut b2 = WidgetNode::new("btn_missing", WidgetKind::Button, 10.0, 50.0);
        b2.navigate_to = "modal:MissingForm".into();
        main_f.root.children.push(b1);
        main_f.root.children.push(b2);

        let settings_f = FormDesign::new_empty("DashboardSettingsForm");
        let graph = build_navigation_graph(&[
            (PathBuf::from("MainForm.uidesign.json"), main_f),
            (PathBuf::from("SettingsForm.uidesign.json"), settings_f),
        ]);
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 2);
        assert_eq!(
            graph.edges[0].resolved_form.as_deref(),
            Some("DashboardSettingsForm")
        );
        assert_eq!(graph.broken_edges().len(), 1);
        assert!(graph.broken_edges()[0].is_modal);
    }
}

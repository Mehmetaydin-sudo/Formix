use crate::document::DesignerDocument;
use crate::schema::{Orientation, WidgetKind, WidgetNode};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const COMPONENTS_FILE_NAME: &str = ".formix-components.json";

/// Reusable widget/container blueprint that can be saved from any designed form
/// and stamped into other forms with automatic unique ID generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomComponent {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub root: WidgetNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentLibrary {
    pub components: Vec<CustomComponent>,
}

impl Default for ComponentLibrary {
    fn default() -> Self {
        Self {
            components: builtin_components(),
        }
    }
}

impl ComponentLibrary {
    pub fn file_path_for_workspace(workspace_root: &Path) -> PathBuf {
        workspace_root.join(COMPONENTS_FILE_NAME)
    }

    pub fn load_for_workspace(workspace_root: &Path) -> Self {
        let path = Self::file_path_for_workspace(workspace_root);
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(lib) = serde_json::from_str::<Self>(&raw) {
                if !lib.components.is_empty() {
                    return lib;
                }
            }
        }
        Self::default()
    }

    pub fn save_for_workspace(&self, workspace_root: &Path) -> Result<PathBuf, std::io::Error> {
        let path = Self::file_path_for_workspace(workspace_root);
        let json = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        fs::write(&path, json)?;
        Ok(path)
    }

    /// Saves (or updates by name) a widget subtree as a reusable component.
    pub fn save_from_widget(
        &mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        node: &WidgetNode,
    ) {
        let clean_name = name.into().trim().to_string();
        if clean_name.is_empty() {
            return;
        }
        let mut cloned = node.clone();
        cloned.x = 0.0;
        cloned.y = 0.0;
        let item = CustomComponent {
            name: clean_name.clone(),
            description: description.into(),
            root: cloned,
        };
        if let Some(existing) = self
            .components
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(&clean_name))
        {
            *existing = item;
        } else {
            self.components.push(item);
        }
    }

    /// Instantiates component `index` into `doc` at `(x, y)` with freshly deduplicated IDs.
    pub fn instantiate_into(
        &self,
        doc: &mut DesignerDocument,
        index: usize,
        x: f32,
        y: f32,
    ) -> Option<String> {
        let comp = self.components.get(index)?;
        let mut used = HashSet::new();
        collect_all_ids(&doc.design.root, &mut used);

        let mut instance = comp.root.clone();
        instance.x = x;
        instance.y = y;
        instance.component_ref = Some(comp.name.clone());
        reassign_unique_ids(&mut instance, &mut used);
        let new_root_id = instance.id.clone();

        doc.push_undo_snapshot();
        doc.design.root.children.push(instance);
        doc.select(Some(new_root_id.clone()));
        doc.mark_dirty();
        Some(new_root_id)
    }

    /// Synchronizes all linked component instances (`component_ref`) inside `doc` from their
    /// master definitions in this library, preserving each instance's position `(x, y)` and `id`.
    /// Returns the number of instances updated.
    pub fn sync_instances_in_doc(&self, doc: &mut DesignerDocument) -> usize {
        let mut used = HashSet::new();
        collect_all_ids(&doc.design.root, &mut used);
        let mut updated = 0usize;
        let mut snapshot_pushed = false;
        self.sync_node_children(
            &mut doc.design.root,
            &mut used,
            &mut updated,
            &mut snapshot_pushed,
        );
        if updated > 0 {
            doc.mark_dirty();
        }
        updated
    }

    fn sync_node_children(
        &self,
        parent: &mut WidgetNode,
        used: &mut HashSet<String>,
        updated: &mut usize,
        _snapshot_pushed: &mut bool,
    ) {
        for child in &mut parent.children {
            if let Some(ref comp_name) = child.component_ref.clone() {
                if let Some(master) = self
                    .components
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(comp_name))
                {
                    let keep_id = child.id.clone();
                    let keep_x = child.x;
                    let keep_y = child.y;
                    let mut fresh = master.root.clone();
                    fresh.id = keep_id;
                    fresh.x = keep_x;
                    fresh.y = keep_y;
                    fresh.component_ref = Some(master.name.clone());
                    for sub in &mut fresh.children {
                        reassign_unique_ids(sub, used);
                    }
                    *child = fresh;
                    *updated += 1;
                    continue;
                }
            }
            self.sync_node_children(child, used, updated, _snapshot_pushed);
        }
    }
}

fn collect_all_ids(node: &WidgetNode, set: &mut HashSet<String>) {
    set.insert(node.id.clone());
    for child in &node.children {
        collect_all_ids(child, set);
    }
}

fn reassign_unique_ids(node: &mut WidgetNode, used: &mut HashSet<String>) {
    if used.contains(&node.id) {
        let prefix = node.kind.id_prefix();
        let mut n = 1usize;
        loop {
            let candidate = format!("{prefix}_{n}");
            if !used.contains(&candidate) {
                node.id = candidate;
                break;
            }
            n += 1;
        }
    }
    used.insert(node.id.clone());
    for child in &mut node.children {
        reassign_unique_ids(child, used);
    }
}

fn builtin_components() -> Vec<CustomComponent> {
    // 1. Search Bar
    let mut search_stack = WidgetNode::new("comp_search_bar", WidgetKind::StackPanel, 0.0, 0.0);
    search_stack.width = 360.0;
    search_stack.height = 44.0;
    search_stack.layout_props.stack_panel.orientation = Orientation::Horizontal;
    search_stack.layout_props.stack_panel.spacing = 8.0;
    let mut txt = WidgetNode::new("txt_query", WidgetKind::TextBox, 0.0, 0.0);
    txt.width = 240.0;
    txt.placeholder = "Search...".to_string();
    let mut btn = WidgetNode::new("btn_search", WidgetKind::Button, 0.0, 0.0);
    btn.width = 96.0;
    btn.text = "Search".to_string();
    btn.events
        .insert("on_click".to_string(), "btn_search_Click".to_string());
    search_stack.children = vec![txt, btn];

    // 2. Login Card
    let mut login_card = WidgetNode::new("grp_login_card", WidgetKind::GroupBox, 0.0, 0.0);
    login_card.text = "Account Sign In".to_string();
    login_card.width = 300.0;
    login_card.height = 190.0;
    let mut u = WidgetNode::new("txt_email", WidgetKind::TextBox, 16.0, 32.0);
    u.width = 268.0;
    u.placeholder = "Email...".to_string();
    let mut p = WidgetNode::new("pwd_pass", WidgetKind::PasswordBox, 16.0, 74.0);
    p.width = 268.0;
    p.placeholder = "Password...".to_string();
    let mut submit = WidgetNode::new("btn_signin", WidgetKind::Button, 16.0, 122.0);
    submit.width = 268.0;
    submit.text = "Sign In".to_string();
    submit
        .events
        .insert("on_click".to_string(), "btn_signin_Click".to_string());
    login_card.children = vec![u, p, submit];

    // 3. Dialog Action Row (Cancel + Save)
    let mut actions = WidgetNode::new("stack_actions", WidgetKind::StackPanel, 0.0, 0.0);
    actions.width = 240.0;
    actions.height = 42.0;
    actions.layout_props.stack_panel.orientation = Orientation::Horizontal;
    actions.layout_props.stack_panel.spacing = 10.0;
    let mut cancel = WidgetNode::new("btn_cancel", WidgetKind::Button, 0.0, 0.0);
    cancel.width = 104.0;
    cancel.text = "Cancel".to_string();
    let mut ok = WidgetNode::new("btn_ok", WidgetKind::Button, 0.0, 0.0);
    ok.width = 104.0;
    ok.text = "Save".to_string();
    ok.events
        .insert("on_click".to_string(), "btn_ok_Click".to_string());
    actions.children = vec![cancel, ok];

    vec![
        CustomComponent {
            name: "Search Bar".to_string(),
            description: "Horizontal search input + Search button".to_string(),
            root: search_stack,
        },
        CustomComponent {
            name: "Login Card".to_string(),
            description: "Grouped email, password, and Sign In button".to_string(),
            root: login_card,
        },
        CustomComponent {
            name: "Action Button Row".to_string(),
            description: "Horizontal Cancel + Save dialog footer".to_string(),
            root: actions,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn instantiates_components_with_unique_ids_and_persists_to_workspace() {
        let mut lib = ComponentLibrary::default();
        assert!(lib.components.len() >= 3);

        let mut doc = DesignerDocument::new_empty("MainForm");
        let id1 = lib
            .instantiate_into(&mut doc, 0, 20.0, 20.0)
            .expect("first instance");
        let id2 = lib
            .instantiate_into(&mut doc, 0, 20.0, 80.0)
            .expect("second instance");
        assert_ne!(id1, id2);
        assert_eq!(doc.design.root.children.len(), 2);

        // Save selected widget as custom component & round-trip to disk
        let sample = doc.design.root.children[0].clone();
        lib.save_from_widget("My Custom Header", "Reusable search header", &sample);

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("formix_comp_lib_{nanos}"));
        let _ = fs::create_dir_all(&dir);
        lib.save_for_workspace(&dir).expect("save lib");
        let loaded = ComponentLibrary::load_for_workspace(&dir);
        assert!(loaded
            .components
            .iter()
            .any(|c| c.name == "My Custom Header"));
        let _ = fs::remove_dir_all(&dir);
    }
}

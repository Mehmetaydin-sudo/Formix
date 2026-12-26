mod layout;
mod tree_ops;

pub use layout::{
    compute_layout_rects, resolve_grid_tracks, AlignOp, CanvasRect, ResizeHandle, SnapGuide,
    WidgetOutlineEntry,
};

use crate::error::DesignerError;
use crate::schema::{is_valid_widget_id, snap_to_grid, FormDesign, WidgetKind, WidgetNode};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use tree_ops::*;

const MAX_UNDO_HISTORY: usize = 100;
const ALIGN_SNAP_THRESHOLD: f32 = 5.0;

/// Full UI-independent visual designer state machine with undo/redo, flexible containers,
/// multi-selection, clipboard copy/paste, alignment toolbar, 8-handle resizing, and smart guides.
#[derive(Debug, Clone)]
pub struct DesignerDocument {
    pub design: FormDesign,
    pub file_path: Option<PathBuf>,
    /// Primary selected widget ID (mirrors last entry of `selected_ids` for convenience).
    pub selected_id: Option<String>,
    /// All currently selected widget IDs (supports multi-select via Shift+Click / marquee box).
    pub selected_ids: Vec<String>,
    pub show_grid: bool,
    pub zoom: f32,
    dirty: bool,
    clipboard: Vec<WidgetNode>,
    undo_stack: VecDeque<FormDesign>,
    redo_stack: Vec<FormDesign>,
}

impl DesignerDocument {
    pub fn new_empty(name: impl Into<String>) -> Self {
        let design = FormDesign::new_empty(name);
        let root_id = design.root.id.clone();
        Self {
            design,
            file_path: None,
            selected_id: Some(root_id.clone()),
            selected_ids: vec![root_id],
            show_grid: true,
            zoom: 1.0,
            dirty: false,
            clipboard: Vec::new(),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn from_json(raw: &str, file_path: Option<PathBuf>) -> Result<Self, DesignerError> {
        let design = FormDesign::from_json(raw)?;
        let root_id = design.root.id.clone();
        Ok(Self {
            design,
            file_path,
            selected_id: Some(root_id.clone()),
            selected_ids: vec![root_id],
            show_grid: true,
            zoom: 1.0,
            dirty: false,
            clipboard: Vec::new(),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn to_json_pretty(&self) -> Result<String, DesignerError> {
        self.design.to_json_pretty()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn has_clipboard(&self) -> bool {
        !self.clipboard.is_empty()
    }

    pub fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(self.design.clone());
        self.redo_stack.clear();
        self.dirty = true;
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop_back() else {
            return false;
        };
        let current = std::mem::replace(&mut self.design, prev);
        self.redo_stack.push(current);
        self.ensure_valid_selection();
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.design, next);
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(current);
        self.ensure_valid_selection();
        self.dirty = true;
        true
    }

    fn ensure_valid_selection(&mut self) {
        let mut existing = HashSet::new();
        collect_ids(&self.design.root, &mut existing);
        self.selected_ids.retain(|id| existing.contains(id));
        if self.selected_ids.is_empty() {
            self.selected_ids.push(self.design.root.id.clone());
        }
        self.selected_id = self.selected_ids.last().cloned();
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selected_ids.clear();
        if let Some(id) = id {
            self.selected_ids.push(id.clone());
            self.selected_id = Some(id);
        } else {
            self.selected_id = None;
        }
    }

    /// Toggles `id` in multi-selection (`Shift+Click`). Excludes root `Window` when mixing with children.
    pub fn toggle_select(&mut self, id: String) {
        if id == self.design.root.id {
            self.select(Some(id));
            return;
        }
        self.selected_ids.retain(|s| s != &self.design.root.id);
        if let Some(pos) = self.selected_ids.iter().position(|s| s == &id) {
            self.selected_ids.remove(pos);
        } else {
            self.selected_ids.push(id);
        }
        if self.selected_ids.is_empty() {
            self.selected_ids.push(self.design.root.id.clone());
        }
        self.selected_id = self.selected_ids.last().cloned();
    }

    /// Selects all non-root widgets whose canvas rect intersects `marquee`.
    pub fn select_in_rect(&mut self, marquee: CanvasRect) -> usize {
        let rects = compute_layout_rects(&self.design.root);
        let mut hits = Vec::new();
        for entry in self.outline_entries() {
            if entry.id == self.design.root.id {
                continue;
            }
            if let Some(r) = rects.get(&entry.id) {
                if r.intersects(marquee) {
                    hits.push(entry.id);
                }
            }
        }
        if hits.is_empty() {
            self.select(Some(self.design.root.id.clone()));
            0
        } else {
            let count = hits.len();
            self.selected_id = hits.last().cloned();
            self.selected_ids = hits;
            count
        }
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.selected_ids.iter().any(|s| s == id)
    }

    pub fn selected_non_root_ids(&self) -> Vec<String> {
        self.selected_ids
            .iter()
            .filter(|id| id.as_str() != self.design.root.id.as_str())
            .cloned()
            .collect()
    }

    pub fn selected_widget(&self) -> Option<&WidgetNode> {
        let id = self.selected_id.as_deref()?;
        self.find_widget(id)
    }

    pub fn selected_widget_mut(&mut self) -> Option<&mut WidgetNode> {
        let id = self.selected_id.clone()?;
        self.find_widget_mut(&id)
    }

    pub fn find_widget(&self, id: &str) -> Option<&WidgetNode> {
        find_node_recursive(&self.design.root, id)
    }

    pub fn find_widget_mut(&mut self, id: &str) -> Option<&mut WidgetNode> {
        find_node_mut_recursive(&mut self.design.root, id)
    }

    /// Computes a widget's rectangle in global canvas coordinates using the responsive layout solver.
    pub fn find_widget_canvas_rect(&self, id: &str) -> Option<CanvasRect> {
        compute_layout_rects(&self.design.root).get(id).copied()
    }

    /// Returns the parent's canvas origin `(px, py)` and interior size `(pw, ph)` for `id`.
    pub fn find_parent_bounds(&self, id: &str) -> Option<CanvasRect> {
        if self.design.root.id == id {
            return None;
        }
        let rects = compute_layout_rects(&self.design.root);
        let parent_id = find_parent_id_recursive(&self.design.root, id)?;
        rects.get(&parent_id).copied()
    }

    /// Produces a depth-first outline list for the Document Outline tree panel.
    pub fn outline_entries(&self) -> Vec<WidgetOutlineEntry> {
        let mut out = Vec::new();
        collect_outline(&self.design.root, 0, &mut out);
        out
    }

    /// Returns a unique widget ID like `btn_1`, `btn_2`, etc.
    pub fn next_unique_id(&self, kind: WidgetKind) -> String {
        let mut existing = HashSet::new();
        collect_ids(&self.design.root, &mut existing);
        let prefix = kind.id_prefix();
        let mut idx = 1usize;
        loop {
            let candidate = format!("{prefix}_{idx}");
            if !existing.contains(&candidate) {
                return candidate;
            }
            idx += 1;
        }
    }

    /// Returns the topmost widget ID under `(canvas_x, canvas_y)`.
    pub fn hit_test(&self, canvas_x: f32, canvas_y: f32) -> Option<String> {
        let rects = compute_layout_rects(&self.design.root);
        let root_rect = rects.get(&self.design.root.id).copied()?;
        if !root_rect.contains(canvas_x, canvas_y) {
            return None;
        }
        hit_test_with_rects(&self.design.root, &rects, canvas_x, canvas_y)
            .or_else(|| Some(self.design.root.id.clone()))
    }

    /// Drops a new widget at canvas coordinates `(canvas_x, canvas_y)`, automatically nesting it
    /// inside a `Panel` / `StackPanel` / `Grid` if dropped over one, snapping to grid, and selecting it.
    pub fn add_widget_at(&mut self, kind: WidgetKind, canvas_x: f32, canvas_y: f32) -> String {
        self.push_undo_snapshot();

        let id = self.next_unique_id(kind);
        let (def_w, def_h) = kind.default_size();
        let rects = compute_layout_rects(&self.design.root);

        let (container_id, container_rect, container_kind) =
            find_container_with_rects(&self.design.root, &rects, canvas_x, canvas_y)
                .unwrap_or_else(|| {
                    (
                        self.design.root.id.clone(),
                        CanvasRect {
                            x: 0.0,
                            y: 0.0,
                            width: self.design.root.width,
                            height: self.design.root.height,
                        },
                        WidgetKind::Window,
                    )
                });

        let top_inset = match container_kind {
            WidgetKind::GroupBox => 18.0,
            WidgetKind::TabControl => 26.0,
            WidgetKind::Card => 34.0,
            _ => 0.0,
        };
        let usable_h = (container_rect.height - top_inset).max(16.0);

        let mut local_x = (canvas_x - container_rect.x - def_w * 0.5).max(0.0);
        let mut local_y = (canvas_y - (container_rect.y + top_inset) - def_h * 0.5).max(0.0);

        if self.design.snap_to_grid {
            local_x = snap_to_grid(local_x, self.design.grid_size);
            local_y = snap_to_grid(local_y, self.design.grid_size);
        }

        local_x = local_x.clamp(0.0, (container_rect.width - def_w).max(0.0));
        local_y = local_y.clamp(0.0, (usable_h - def_h).max(0.0));

        let mut node = WidgetNode::new(id.clone(), kind, local_x, local_y);

        // If dropped into a `Grid`, auto-assign the nearest `(grid_row, grid_col)` cell!
        if container_kind == WidgetKind::Grid {
            if let Some(grid_node) = self.find_widget(&container_id) {
                let gp = &grid_node.layout_props.grid;
                let row_tracks = resolve_grid_tracks(
                    &gp.rows,
                    (container_rect.height - 12.0).max(20.0),
                    gp.row_spacing,
                );
                let col_tracks = resolve_grid_tracks(
                    &gp.columns,
                    (container_rect.width - 12.0).max(20.0),
                    gp.col_spacing,
                );
                let rel_y = (canvas_y - container_rect.y - 6.0).max(0.0);
                let rel_x = (canvas_x - container_rect.x - 6.0).max(0.0);
                node.layout_props.grid_row = nearest_track(&row_tracks, rel_y);
                node.layout_props.grid_col = nearest_track(&col_tracks, rel_x);
            }
        }

        if let Some(container) = self.find_widget_mut(&container_id) {
            container.children.push(node);
        } else {
            self.design.root.children.push(node);
        }

        self.select(Some(id.clone()));
        id
    }

    /// Inserts a widget at a clean staggered position (used when double-clicking Toolbox items).
    pub fn quick_add_widget(&mut self, kind: WidgetKind) -> String {
        // If a container (`Panel` / `StackPanel` / `Grid`) is currently selected, add directly inside it!
        if let Some(sel) = self.selected_widget() {
            if sel.kind.is_container() && sel.id != self.design.root.id {
                if let Some(rect) = self.find_widget_canvas_rect(&sel.id) {
                    return self.add_widget_at(kind, rect.center_x(), rect.center_y());
                }
            }
        }
        let count = self.design.root.children.len() as f32;
        let step = self.design.grid_size.max(8.0) * 3.0;
        let (def_w, def_h) = kind.default_size();
        let x = 24.0 + (count * step) % ((self.design.root.width - def_w - 32.0).max(40.0));
        let y = 24.0 + (count * step) % ((self.design.root.height - def_h - 32.0).max(40.0));
        self.add_widget_at(kind, x + def_w * 0.5, y + def_h * 0.5)
    }

    pub fn delete_widget(&mut self, id: &str) -> Result<(), DesignerError> {
        if self.design.root.id == id {
            return Err(DesignerError::CannotDeleteRoot);
        }
        if self.find_widget(id).is_none() {
            return Err(DesignerError::WidgetNotFound(id.to_string()));
        }
        self.push_undo_snapshot();
        remove_node_recursive(&mut self.design.root, id);
        self.ensure_valid_selection();
        Ok(())
    }

    pub fn delete_selected(&mut self) -> Result<bool, DesignerError> {
        let targets = self.selected_non_root_ids();
        if targets.is_empty() {
            if self.selected_id.as_deref() == Some(self.design.root.id.as_str()) {
                return Err(DesignerError::CannotDeleteRoot);
            }
            return Ok(false);
        }
        self.push_undo_snapshot();
        for id in targets {
            remove_node_recursive(&mut self.design.root, &id);
        }
        self.ensure_valid_selection();
        Ok(true)
    }

    /// Copies all selected non-root widgets into the internal designer clipboard (`Ctrl+C`).
    pub fn copy_selected(&mut self) -> usize {
        let targets = self.selected_non_root_ids();
        let mut copied = Vec::new();
        for id in targets {
            if let Some(node) = self.find_widget(&id) {
                copied.push(node.clone());
            }
        }
        let count = copied.len();
        if count > 0 {
            self.clipboard = copied;
        }
        count
    }

    /// Pastes clipboard widgets with fresh unique IDs and `+16px` offset (`Ctrl+V`).
    pub fn paste_clipboard(&mut self) -> Vec<String> {
        if self.clipboard.is_empty() {
            return Vec::new();
        }
        self.push_undo_snapshot();

        let mut existing = HashSet::new();
        collect_ids(&self.design.root, &mut existing);
        let offset = 16.0_f32;
        let mut pasted_ids = Vec::new();

        // Determine target container: selected container if any, else root Window.
        let target_container_id = self
            .selected_widget()
            .filter(|w| w.kind.is_container())
            .map(|w| w.id.clone())
            .unwrap_or_else(|| self.design.root.id.clone());

        for mut node in self.clipboard.clone() {
            node.x += offset;
            node.y += offset;
            assign_unique_ids_recursive(&mut node, &mut existing);
            let new_id = node.id.clone();
            if let Some(container) = self.find_widget_mut(&target_container_id) {
                container.children.push(node);
            } else {
                self.design.root.children.push(node);
            }
            pasted_ids.push(new_id);
        }

        // Shift clipboard so repeated Ctrl+V cascades neatly.
        for item in &mut self.clipboard {
            item.x += offset;
            item.y += offset;
        }

        if !pasted_ids.is_empty() {
            self.selected_id = pasted_ids.last().cloned();
            self.selected_ids = pasted_ids.clone();
        }
        pasted_ids
    }

    /// Clones the selected non-root widget(s) with fresh unique IDs, offset by `2 * grid_size`.
    pub fn duplicate_selected(&mut self) -> Option<String> {
        let targets = self.selected_non_root_ids();
        if targets.is_empty() {
            return None;
        }
        let offset = (self.design.grid_size * 2.0).max(16.0);
        let mut existing = HashSet::new();
        collect_ids(&self.design.root, &mut existing);

        let mut to_insert = Vec::new();
        for id in &targets {
            if let Some(mut cloned) = self.find_widget(id).cloned() {
                cloned.x += offset;
                cloned.y += offset;
                assign_unique_ids_recursive(&mut cloned, &mut existing);
                to_insert.push((id.clone(), cloned));
            }
        }
        if to_insert.is_empty() {
            return None;
        }

        self.push_undo_snapshot();
        let mut new_ids = Vec::new();
        for (orig_id, cloned) in to_insert {
            let new_id = cloned.id.clone();
            if insert_sibling_after(&mut self.design.root, &orig_id, cloned) {
                new_ids.push(new_id);
            }
        }
        let last = new_ids.last().cloned();
        if !new_ids.is_empty() {
            self.selected_ids = new_ids;
            self.selected_id = last.clone();
        }
        last
    }

    pub fn rename_widget_id(&mut self, old_id: &str, new_id: &str) -> Result<(), DesignerError> {
        let trimmed = new_id.trim();
        if trimmed == old_id {
            return Ok(());
        }
        if !is_valid_widget_id(trimmed) {
            return Err(DesignerError::InvalidWidgetId(trimmed.to_string()));
        }
        if self.find_widget(trimmed).is_some() {
            return Err(DesignerError::DuplicateWidgetId(trimmed.to_string()));
        }
        if self.find_widget(old_id).is_none() {
            return Err(DesignerError::WidgetNotFound(old_id.to_string()));
        }

        self.push_undo_snapshot();
        if let Some(widget) = self.find_widget_mut(old_id) {
            widget.id = trimmed.to_string();
        }
        for sel in &mut self.selected_ids {
            if sel == old_id {
                *sel = trimmed.to_string();
            }
        }
        if self.selected_id.as_deref() == Some(old_id) {
            self.selected_id = Some(trimmed.to_string());
        }
        Ok(())
    }

    /// Returns the immediate parent container ID of `id`, if `id` is not the root window.
    pub fn find_parent_id(&self, id: &str) -> Option<String> {
        if id == self.design.root.id {
            return None;
        }
        find_parent_id_recursive(&self.design.root, id)
    }

    /// Finds the deepest container under `(px, py)` that can accept `moving_ids` without
    /// creating an ancestry cycle (never returns any moving widget or its descendants).
    pub fn find_drop_container_for(
        &self,
        moving_ids: &[String],
        px: f32,
        py: f32,
    ) -> Option<(String, CanvasRect)> {
        if moving_ids.is_empty() {
            return None;
        }
        let mut excluded = HashSet::new();
        for id in moving_ids {
            if let Some(node) = self.find_widget(id) {
                collect_ids(node, &mut excluded);
            }
        }
        let rects = compute_layout_rects(&self.design.root);
        if let Some((cid, crect)) =
            find_drop_container_recursive(&self.design.root, &rects, &excluded, px, py)
        {
            return Some((cid, crect));
        }
        let root_rect = *rects.get(&self.design.root.id)?;
        if root_rect.contains(px, py) {
            Some((self.design.root.id.clone(), root_rect))
        } else {
            None
        }
    }

    /// Reparents `widget_ids` into `new_parent_id`, preserving their visual canvas positions
    /// by converting absolute coordinates into the new parent's local coordinate space.
    /// Returns `true` if at least one widget changed parent.
    pub fn reparent_widgets(&mut self, widget_ids: &[String], new_parent_id: &str) -> bool {
        let Some(target_kind) = self.find_widget(new_parent_id).map(|n| n.kind) else {
            return false;
        };
        if !target_kind.is_container() {
            return false;
        }

        let rects = compute_layout_rects(&self.design.root);
        let Some(&target_abs) = rects.get(new_parent_id) else {
            return false;
        };

        let mut moved_any = false;
        for id in widget_ids {
            if id == &self.design.root.id || id == new_parent_id {
                continue;
            }
            if self.find_parent_id(id).as_deref() == Some(new_parent_id) {
                continue;
            }
            // Reject cycles (cannot move a container into its own descendant).
            if let Some(node) = self.find_widget(id) {
                let mut subtree_ids = HashSet::new();
                collect_ids(node, &mut subtree_ids);
                if subtree_ids.contains(new_parent_id) {
                    continue;
                }
            } else {
                continue;
            }

            let old_abs = rects.get(id).copied();
            if let Some(mut extracted) = extract_node_recursive(&mut self.design.root, id) {
                if let Some(abs) = old_abs {
                    let mut local_x = (abs.x - target_abs.x).max(0.0);
                    let mut local_y = (abs.y - target_abs.y).max(0.0);
                    if self.design.snap_to_grid {
                        local_x = snap_to_grid(local_x, self.design.grid_size);
                        local_y = snap_to_grid(local_y, self.design.grid_size);
                    }
                    extracted.x = local_x;
                    extracted.y = local_y;
                }
                if let Some(target_node) = self.find_widget_mut(new_parent_id) {
                    target_node.children.push(extracted);
                    moved_any = true;
                }
            }
        }

        if moved_any {
            self.dirty = true;
        }
        moved_any
    }

    /// Moves a single widget from drag-start `(start_local_x, start_local_y)` by `(dx, dy)`.
    pub fn move_widget_from(
        &mut self,
        id: &str,
        start_local_x: f32,
        start_local_y: f32,
        dx: f32,
        dy: f32,
    ) -> Vec<SnapGuide> {
        self.move_group_from(&[(id.to_string(), start_local_x, start_local_y)], dx, dy)
    }

    /// Moves one or more selected widgets together from their drag-start local positions.
    pub fn move_group_from(
        &mut self,
        start_positions: &[(String, f32, f32)],
        dx: f32,
        dy: f32,
    ) -> Vec<SnapGuide> {
        let Some((primary_id, primary_sx, primary_sy)) = start_positions.first() else {
            return Vec::new();
        };
        if primary_id == &self.design.root.id {
            return Vec::new();
        }
        let Some(parent_bounds) = self.find_parent_bounds(primary_id) else {
            return Vec::new();
        };
        let Some((w, h)) = self.find_widget(primary_id).map(|n| (n.width, n.height)) else {
            return Vec::new();
        };

        let mut target_x = primary_sx + dx;
        let mut target_y = primary_sy + dy;
        if self.design.snap_to_grid {
            target_x = snap_to_grid(target_x, self.design.grid_size);
            target_y = snap_to_grid(target_y, self.design.grid_size);
        }

        let moving_set: HashSet<&str> = start_positions
            .iter()
            .map(|(id, _, _)| id.as_str())
            .collect();
        let sibling_rects = self.sibling_local_rects_excluding(primary_id, &moving_set);
        let (snapped_x, snapped_y, guides) = compute_alignment_snaps(
            target_x,
            target_y,
            w,
            h,
            &sibling_rects,
            parent_bounds.x,
            parent_bounds.y,
        );

        let effective_dx = snapped_x - primary_sx;
        let effective_dy = snapped_y - primary_sy;

        for (id, sx, sy) in start_positions {
            if let Some(p_bounds) = self.find_parent_bounds(id) {
                if let Some(widget) = self.find_widget_mut(id) {
                    widget.x =
                        (sx + effective_dx).clamp(0.0, (p_bounds.width - widget.width).max(0.0));
                    widget.y =
                        (sy + effective_dy).clamp(0.0, (p_bounds.height - widget.height).max(0.0));
                    self.dirty = true;
                }
            }
        }

        guides
    }

    /// Nudges all selected non-root widgets by `(dx, dy)` pixels (arrow keys).
    pub fn nudge_selected(&mut self, dx: f32, dy: f32) -> bool {
        let targets = self.selected_non_root_ids();
        if targets.is_empty() {
            return false;
        }
        self.push_undo_snapshot();
        let mut moved = false;
        for id in targets {
            if let Some(parent_bounds) = self.find_parent_bounds(&id) {
                if let Some(widget) = self.find_widget_mut(&id) {
                    widget.x =
                        (widget.x + dx).clamp(0.0, (parent_bounds.width - widget.width).max(0.0));
                    widget.y =
                        (widget.y + dy).clamp(0.0, (parent_bounds.height - widget.height).max(0.0));
                    moved = true;
                }
            }
        }
        moved
    }

    /// Aligns or evenly distributes selected widgets (`AlignLeft`, `CenterH`, `Right`, `DistributeH`, etc.).
    pub fn align_selected(&mut self, op: AlignOp) -> bool {
        let targets = self.selected_non_root_ids();
        if targets.is_empty() {
            return false;
        }

        // Single-widget convenience: align relative to parent bounds.
        if targets.len() == 1 {
            let id = &targets[0];
            let Some(parent) = self.find_parent_bounds(id) else {
                return false;
            };
            let snap = self.design.snap_to_grid;
            let grid = self.design.grid_size;
            let snap_v = |v: f32| if snap { snap_to_grid(v, grid) } else { v };
            self.push_undo_snapshot();
            if let Some(w) = self.find_widget_mut(id) {
                match op {
                    AlignOp::Left => w.x = 0.0,
                    AlignOp::CenterH => w.x = snap_v(((parent.width - w.width) * 0.5).max(0.0)),
                    AlignOp::Right => w.x = (parent.width - w.width).max(0.0),
                    AlignOp::Top => w.y = 0.0,
                    AlignOp::MiddleV => w.y = snap_v(((parent.height - w.height) * 0.5).max(0.0)),
                    AlignOp::Bottom => w.y = (parent.height - w.height).max(0.0),
                    AlignOp::DistributeH
                    | AlignOp::DistributeV
                    | AlignOp::SameWidth
                    | AlignOp::SameHeight
                    | AlignOp::SameSize => return false,
                }
                return true;
            }
            return false;
        }

        // Multi-widget alignment / distribution.
        let mut items: Vec<(String, f32, f32, f32, f32)> = targets
            .iter()
            .filter_map(|id| {
                let w = self.find_widget(id)?;
                Some((id.clone(), w.x, w.y, w.width, w.height))
            })
            .collect();
        if items.len() < 2 {
            return false;
        }

        let min_x = items.iter().map(|i| i.1).fold(f32::INFINITY, f32::min);
        let max_right = items
            .iter()
            .map(|i| i.1 + i.3)
            .fold(f32::NEG_INFINITY, f32::max);
        let center_x = (min_x + max_right) * 0.5;

        let min_y = items.iter().map(|i| i.2).fold(f32::INFINITY, f32::min);
        let max_bottom = items
            .iter()
            .map(|i| i.2 + i.4)
            .fold(f32::NEG_INFINITY, f32::max);
        let center_y = (min_y + max_bottom) * 0.5;

        self.push_undo_snapshot();

        match op {
            AlignOp::Left => {
                for (id, _, _, _, _) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.x = min_x;
                    }
                }
            }
            AlignOp::CenterH => {
                for (id, _, _, width, _) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.x = (center_x - width * 0.5).max(0.0);
                    }
                }
            }
            AlignOp::Right => {
                for (id, _, _, width, _) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.x = (max_right - width).max(0.0);
                    }
                }
            }
            AlignOp::Top => {
                for (id, _, _, _, _) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.y = min_y;
                    }
                }
            }
            AlignOp::MiddleV => {
                for (id, _, _, _, height) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.y = (center_y - height * 0.5).max(0.0);
                    }
                }
            }
            AlignOp::Bottom => {
                for (id, _, _, _, height) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.y = (max_bottom - height).max(0.0);
                    }
                }
            }
            AlignOp::DistributeH => {
                if items.len() < 3 {
                    return false;
                }
                items.sort_by(|a, b| a.1.total_cmp(&b.1));
                let first_x = items[0].1;
                let last_right = items[items.len() - 1].1 + items[items.len() - 1].3;
                let total_w: f32 = items.iter().map(|i| i.3).sum();
                let gap = ((last_right - first_x) - total_w) / ((items.len() - 1) as f32);
                let mut cursor = first_x;
                for (id, _, _, width, _) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.x = cursor.max(0.0);
                    }
                    cursor += width + gap;
                }
            }
            AlignOp::DistributeV => {
                if items.len() < 3 {
                    return false;
                }
                items.sort_by(|a, b| a.2.total_cmp(&b.2));
                let first_y = items[0].2;
                let last_bottom = items[items.len() - 1].2 + items[items.len() - 1].4;
                let total_h: f32 = items.iter().map(|i| i.4).sum();
                let gap = ((last_bottom - first_y) - total_h) / ((items.len() - 1) as f32);
                let mut cursor = first_y;
                for (id, _, _, _, height) in &items {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.y = cursor.max(0.0);
                    }
                    cursor += height + gap;
                }
            }
            AlignOp::SameWidth => {
                let target_w = items[0].3;
                for (id, _, _, _, _) in &items[1..] {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.width = target_w.max(w.kind.min_size().0);
                    }
                }
            }
            AlignOp::SameHeight => {
                let target_h = items[0].4;
                for (id, _, _, _, _) in &items[1..] {
                    if let Some(w) = self.find_widget_mut(id) {
                        w.height = target_h.max(w.kind.min_size().1);
                    }
                }
            }
            AlignOp::SameSize => {
                let target_w = items[0].3;
                let target_h = items[0].4;
                for (id, _, _, _, _) in &items[1..] {
                    if let Some(w) = self.find_widget_mut(id) {
                        let (mw, mh) = w.kind.min_size();
                        w.width = target_w.max(mw);
                        w.height = target_h.max(mh);
                    }
                }
            }
        }

        true
    }

    /// Groups all selected non-root widgets into a new container (`Panel` or `StackPanel`)
    /// positioned around their combined bounding box (`Ctrl+G`). Returns the new container ID.
    pub fn group_selected_into(&mut self, container_kind: WidgetKind) -> Option<String> {
        if !container_kind.is_container() || container_kind == WidgetKind::Window {
            return None;
        }
        let targets = self.selected_non_root_ids();
        if targets.is_empty() {
            return None;
        }
        let parent_id = self.find_parent_id(&targets[0])?;
        // Only group siblings sharing the same parent cleanly
        if !targets
            .iter()
            .all(|id| self.find_parent_id(id).as_deref() == Some(parent_id.as_str()))
        {
            return None;
        }

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_r = f32::NEG_INFINITY;
        let mut max_b = f32::NEG_INFINITY;
        for id in &targets {
            let w = self.find_widget(id)?;
            min_x = min_x.min(w.x);
            min_y = min_y.min(w.y);
            max_r = max_r.max(w.x + w.width);
            max_b = max_b.max(w.y + w.height);
        }
        let pad = 8.0;
        let gx = (min_x - pad).max(0.0);
        let gy = (min_y - pad).max(0.0);
        let gw = (max_r - gx + pad).max(container_kind.min_size().0);
        let gh = (max_b - gy + pad).max(container_kind.min_size().1);

        self.push_undo_snapshot();
        let group_id = self.next_unique_id(container_kind);
        let mut group = WidgetNode::new(group_id.clone(), container_kind, gx, gy);
        group.width = gw;
        group.height = gh;

        for id in &targets {
            if let Some(mut extracted) = extract_node_recursive(&mut self.design.root, id) {
                extracted.x = (extracted.x - gx).max(0.0);
                extracted.y = (extracted.y - gy).max(0.0);
                group.children.push(extracted);
            }
        }
        if let Some(parent) = self.find_widget_mut(&parent_id) {
            parent.children.push(group);
        }
        self.select(Some(group_id.clone()));
        Some(group_id)
    }

    /// Ungroups the currently selected container (`Ctrl+Shift+G`), promoting its children
    /// back into the container's parent at preserved coordinates.
    pub fn ungroup_selected(&mut self) -> bool {
        let Some(cid) = self.selected_id.clone() else {
            return false;
        };
        if cid == self.design.root.id {
            return false;
        }
        let Some(parent_id) = self.find_parent_id(&cid) else {
            return false;
        };
        let Some(container) = self.find_widget(&cid) else {
            return false;
        };
        if !container.kind.is_container() || container.children.is_empty() {
            return false;
        }

        self.push_undo_snapshot();
        let Some(mut extracted_container) = extract_node_recursive(&mut self.design.root, &cid)
        else {
            return false;
        };
        let ox = extracted_container.x;
        let oy = extracted_container.y;
        let mut promoted_ids = Vec::new();
        for child in &mut extracted_container.children {
            child.x += ox;
            child.y += oy;
            promoted_ids.push(child.id.clone());
        }
        if let Some(parent) = self.find_widget_mut(&parent_id) {
            parent.children.extend(extracted_container.children);
        }
        self.selected_ids = promoted_ids;
        self.selected_id = self.selected_ids.last().cloned();
        true
    }

    /// Resizes a widget (or the root `Window`) using any of the 8 resize handles from its
    /// drag-start local rect `(start_x, start_y, start_w, start_h)`.
    pub fn resize_widget_from(
        &mut self,
        id: &str,
        start_rect: CanvasRect,
        handle: ResizeHandle,
        dx: f32,
        dy: f32,
    ) {
        let is_root = id == self.design.root.id;
        let Some(kind) = self.find_widget(id).map(|w| w.kind) else {
            return;
        };
        let (min_w, min_h) = kind.min_size();
        let grid = self.design.grid_size;
        let snap = self.design.snap_to_grid;

        let mut left = start_rect.x;
        let mut top = start_rect.y;
        let mut right = start_rect.right();
        let mut bottom = start_rect.bottom();

        let snap_val = |v: f32| if snap { snap_to_grid(v, grid) } else { v };

        match handle {
            ResizeHandle::NorthWest => {
                if !is_root {
                    left = snap_val(left + dx).min(right - min_w);
                    top = snap_val(top + dy).min(bottom - min_h);
                }
            }
            ResizeHandle::North => {
                if !is_root {
                    top = snap_val(top + dy).min(bottom - min_h);
                }
            }
            ResizeHandle::NorthEast => {
                right = snap_val(right + dx).max(left + min_w);
                if !is_root {
                    top = snap_val(top + dy).min(bottom - min_h);
                }
            }
            ResizeHandle::East => {
                right = snap_val(right + dx).max(left + min_w);
            }
            ResizeHandle::SouthEast => {
                right = snap_val(right + dx).max(left + min_w);
                bottom = snap_val(bottom + dy).max(top + min_h);
            }
            ResizeHandle::South => {
                bottom = snap_val(bottom + dy).max(top + min_h);
            }
            ResizeHandle::SouthWest => {
                if !is_root {
                    left = snap_val(left + dx).min(right - min_w);
                }
                bottom = snap_val(bottom + dy).max(top + min_h);
            }
            ResizeHandle::West => {
                if !is_root {
                    left = snap_val(left + dx).min(right - min_w);
                }
            }
        }

        if !is_root {
            if let Some(parent) = self.find_parent_bounds(id) {
                left = left.max(0.0);
                top = top.max(0.0);
                right = right.min(parent.width).max(left + min_w);
                bottom = bottom.min(parent.height).max(top + min_h);
            }
        }

        if let Some(widget) = self.find_widget_mut(id) {
            if !is_root {
                widget.x = left;
                widget.y = top;
            }
            widget.width = (right - left).max(min_w);
            widget.height = (bottom - top).max(min_h);
            self.dirty = true;
        }
    }

    pub fn bring_selected_to_front(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        let moved = reorder_child_recursive(&mut self.design.root, &id, true);
        if moved {
            self.dirty = true;
        }
        moved
    }

    pub fn send_selected_to_back(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        let moved = reorder_child_recursive(&mut self.design.root, &id, false);
        if moved {
            self.dirty = true;
        }
        moved
    }

    pub fn move_selected_forward(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        let moved = step_child_z_order_recursive(&mut self.design.root, &id, 1);
        if moved {
            self.dirty = true;
        }
        moved
    }

    pub fn move_selected_backward(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        let moved = step_child_z_order_recursive(&mut self.design.root, &id, -1);
        if moved {
            self.dirty = true;
        }
        moved
    }

    pub fn toggle_lock(&mut self, id: &str) -> bool {
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        if let Some(w) = self.find_widget_mut(id) {
            w.locked = !w.locked;
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn toggle_visibility(&mut self, id: &str) -> bool {
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        if let Some(w) = self.find_widget_mut(id) {
            w.style.visible = !w.style.visible;
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn is_widget_locked(&self, id: &str) -> bool {
        self.find_widget(id).map(|w| w.locked).unwrap_or(false)
    }

    /// Assigns clean top-to-bottom, left-to-right `tab_index` values to all interactive controls.
    pub fn auto_assign_tab_order(&mut self) -> usize {
        let rects = compute_layout_rects(&self.design.root);
        let mut focusable: Vec<(String, f32, f32)> = Vec::new();
        collect_focusable_ids(&self.design.root, &rects, &mut focusable);
        focusable.sort_by(|a, b| {
            let row_a = (a.2 / 16.0).round() as i32;
            let row_b = (b.2 / 16.0).round() as i32;
            row_a
                .cmp(&row_b)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        if focusable.is_empty() {
            return 0;
        }
        self.push_undo_snapshot();
        let count = focusable.len();
        for (idx, (id, _, _)) in focusable.into_iter().enumerate() {
            if let Some(w) = self.find_widget_mut(&id) {
                w.tab_index = Some((idx + 1) as u32);
            }
        }
        self.dirty = true;
        count
    }

    pub fn set_tab_index(&mut self, id: &str, tab_index: Option<u32>) -> bool {
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        if let Some(w) = self.find_widget_mut(id) {
            w.tab_index = tab_index;
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn center_selected_horizontally(&mut self) -> bool {
        self.align_selected(AlignOp::CenterH)
    }

    fn sibling_local_rects_excluding(
        &self,
        id: &str,
        excluding: &HashSet<&str>,
    ) -> Vec<CanvasRect> {
        let mut out = Vec::new();
        collect_sibling_rects(&self.design.root, id, excluding, &mut out);
        out
    }
}

#[cfg(test)]
mod reparent_tests {
    use super::*;

    #[test]
    fn reparents_widget_into_container_and_prevents_cycles() {
        let mut doc = DesignerDocument::new_empty("MainForm");
        let panel_id = doc.add_widget_at(WidgetKind::Panel, 100.0, 100.0);
        let root_id = doc.design.root.id.clone();
        doc.select(Some(root_id.clone()));
        let btn_id = doc.add_widget_at(WidgetKind::Button, 20.0, 20.0);

        assert_eq!(
            doc.find_parent_id(&btn_id).as_deref(),
            Some(root_id.as_str())
        );

        // Drop button into panel (panel spans roughly 100..300, 100..260)
        let target = doc
            .find_drop_container_for(std::slice::from_ref(&btn_id), 130.0, 140.0)
            .expect("panel drop target");
        assert_eq!(target.0, panel_id);
        assert!(doc.reparent_widgets(std::slice::from_ref(&btn_id), &panel_id));
        assert_eq!(
            doc.find_parent_id(&btn_id).as_deref(),
            Some(panel_id.as_str())
        );

        // Moving panel into its own nested child must be rejected
        let nested_panel = doc.add_widget_at(WidgetKind::StackPanel, 120.0, 120.0);
        assert_eq!(
            doc.find_parent_id(&nested_panel).as_deref(),
            Some(panel_id.as_str())
        );
        assert!(!doc.reparent_widgets(std::slice::from_ref(&panel_id), &nested_panel));
        assert_eq!(
            doc.find_parent_id(&panel_id).as_deref(),
            Some(root_id.as_str())
        );

        // Moving button back out to root window succeeds
        assert!(doc.reparent_widgets(std::slice::from_ref(&btn_id), &root_id));
        assert_eq!(
            doc.find_parent_id(&btn_id).as_deref(),
            Some(root_id.as_str())
        );
    }

    #[test]
    fn copy_paste_duplicate_undo_redo_and_rename_work_cleanly() {
        let mut doc = DesignerDocument::new_empty("MainForm");
        let b1 = doc.add_widget_at(WidgetKind::Button, 40.0, 40.0);
        doc.select(Some(b1.clone()));

        assert_eq!(doc.copy_selected(), 1);
        assert!(doc.has_clipboard());
        let pasted = doc.paste_clipboard();
        assert_eq!(pasted.len(), 1);
        assert_ne!(pasted[0], b1);

        let dup = doc.duplicate_selected().expect("duplicate");
        assert_ne!(dup, pasted[0]);
        assert_eq!(doc.design.root.children.len(), 3);

        // Undo / Redo round-trip
        assert!(doc.can_undo());
        assert!(doc.undo());
        assert_eq!(doc.design.root.children.len(), 2);
        assert!(doc.can_redo());
        assert!(doc.redo());
        assert_eq!(doc.design.root.children.len(), 3);

        // Rename valid & reject duplicate/invalid
        doc.rename_widget_id(&b1, "btn_primary")
            .expect("valid rename");
        assert!(doc.find_widget("btn_primary").is_some());
        assert!(doc.rename_widget_id(&dup, "btn_primary").is_err());
        assert!(doc.rename_widget_id(&dup, "123 invalid").is_err());
    }

    #[test]
    fn align_lock_visibility_z_order_and_tab_order_operations() {
        let mut doc = DesignerDocument::new_empty("AlignForm");
        let a = doc.add_widget_at(WidgetKind::Button, 20.0, 30.0);
        let b = doc.add_widget_at(WidgetKind::TextBox, 100.0, 90.0);
        let c = doc.add_widget_at(WidgetKind::CheckBox, 260.0, 150.0);

        // Multi-select all 3 and align Left
        doc.select(Some(a.clone()));
        doc.toggle_select(b.clone());
        doc.toggle_select(c.clone());
        assert!(doc.align_selected(AlignOp::Left));
        let ax = doc.find_widget(&a).expect("a").x;
        let bx = doc.find_widget(&b).expect("b").x;
        let cx = doc.find_widget(&c).expect("c").x;
        assert!((ax - bx).abs() < 0.01);
        assert!((bx - cx).abs() < 0.01);

        // Lock & visibility toggles
        assert!(!doc.is_widget_locked(&a));
        assert!(doc.toggle_lock(&a));
        assert!(doc.is_widget_locked(&a));
        assert!(doc.toggle_visibility(&b));
        assert!(!doc.find_widget(&b).expect("b").style.visible);

        // Z-order bring to front / send to back
        doc.select(Some(a.clone()));
        assert!(doc.bring_selected_to_front());
        assert_eq!(
            doc.design.root.children.last().map(|w| w.id.as_str()),
            Some(a.as_str())
        );
        assert!(doc.send_selected_to_back());
        assert_eq!(
            doc.design.root.children.first().map(|w| w.id.as_str()),
            Some(a.as_str())
        );

        // Auto assign tab order skips hidden widget `b` (2 assigned), then includes all 3 once shown
        assert_eq!(doc.auto_assign_tab_order(), 2);
        assert!(doc.toggle_visibility(&b));
        assert_eq!(doc.auto_assign_tab_order(), 3);
        assert!(doc.find_widget(&a).expect("a").tab_index.is_some());

        // SameWidth / SameHeight / SameSize + Group / Ungroup round-trip
        doc.find_widget_mut(&a).expect("a").width = 180.0;
        doc.find_widget_mut(&a).expect("a").height = 44.0;
        doc.select(Some(a.clone()));
        doc.toggle_select(b.clone());
        assert!(doc.align_selected(AlignOp::SameSize));
        assert!((doc.find_widget(&b).expect("b").width - 180.0).abs() < 0.01);
        assert!((doc.find_widget(&b).expect("b").height - 44.0).abs() < 0.01);

        let group_id = doc
            .group_selected_into(WidgetKind::Panel)
            .expect("group selected into panel");
        assert_eq!(doc.find_widget(&group_id).expect("grp").children.len(), 2);
        assert!(doc.ungroup_selected());
        assert!(doc.find_widget(&group_id).is_none());
        assert!(doc.find_widget(&a).is_some());
        assert!(doc.find_widget(&b).is_some());
    }
}

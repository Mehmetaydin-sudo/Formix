use crate::error::DesignerError;
use crate::schema::{is_valid_widget_id, snap_to_grid, FormDesign, WidgetKind, WidgetNode};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

const MAX_UNDO_HISTORY: usize = 100;
const ALIGN_SNAP_THRESHOLD: f32 = 5.0;

/// Axis-aligned rectangle in form-canvas coordinates (relative to the `Window` interior).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl CanvasRect {
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn center_x(self) -> f32 {
        self.x + self.width * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.y + self.height * 0.5
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

/// All 8 Visual Studio resize handles around a selected widget or root window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

impl ResizeHandle {
    pub const ALL: [Self; 8] = [
        Self::NorthWest,
        Self::North,
        Self::NorthEast,
        Self::East,
        Self::SouthEast,
        Self::South,
        Self::SouthWest,
        Self::West,
    ];

    /// Normalized `(u, v)` anchor position on a `[0..1, 0..1]` rect.
    pub const fn normalized_pos(self) -> (f32, f32) {
        match self {
            Self::NorthWest => (0.0, 0.0),
            Self::North => (0.5, 0.0),
            Self::NorthEast => (1.0, 0.0),
            Self::East => (1.0, 0.5),
            Self::SouthEast => (1.0, 1.0),
            Self::South => (0.5, 1.0),
            Self::SouthWest => (0.0, 1.0),
            Self::West => (0.0, 0.5),
        }
    }
}

/// Alignment guide rendered while dragging or resizing a widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapGuide {
    Vertical(f32),
    Horizontal(f32),
}

/// Flat display entry for the Document Outline hierarchy tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetOutlineEntry {
    pub id: String,
    pub kind: WidgetKind,
    pub text: String,
    pub depth: usize,
}

/// Full UI-independent visual designer state machine with undo/redo, nested container support,
/// hit testing, 8-handle resizing, and smart alignment guides.
#[derive(Debug, Clone)]
pub struct DesignerDocument {
    pub design: FormDesign,
    pub file_path: Option<PathBuf>,
    pub selected_id: Option<String>,
    pub show_grid: bool,
    pub zoom: f32,
    dirty: bool,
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
            selected_id: Some(root_id),
            show_grid: true,
            zoom: 1.0,
            dirty: false,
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
            selected_id: Some(root_id),
            show_grid: true,
            zoom: 1.0,
            dirty: false,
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
        if let Some(ref id) = self.selected_id {
            if self.find_widget(id).is_none() {
                self.selected_id = Some(self.design.root.id.clone());
            }
        }
    }

    pub fn select(&mut self, id: Option<String>) {
        self.selected_id = id;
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

    /// Computes a widget's rectangle in global canvas coordinates (offset by parent `Panel`s).
    pub fn find_widget_canvas_rect(&self, id: &str) -> Option<CanvasRect> {
        find_canvas_rect_recursive(&self.design.root, id, 0.0, 0.0)
    }

    /// Returns the parent's canvas origin `(px, py)` and interior size `(pw, ph)` for `id`.
    pub fn find_parent_bounds(&self, id: &str) -> Option<CanvasRect> {
        if self.design.root.id == id {
            return None;
        }
        find_parent_bounds_recursive(&self.design.root, id, 0.0, 0.0)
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
        let root_rect = CanvasRect {
            x: 0.0,
            y: 0.0,
            width: self.design.root.width,
            height: self.design.root.height,
        };
        if !root_rect.contains(canvas_x, canvas_y) {
            return None;
        }
        hit_test_children(&self.design.root, canvas_x, canvas_y, 0.0, 0.0)
            .or_else(|| Some(self.design.root.id.clone()))
    }

    /// Drops a new widget at canvas coordinates `(canvas_x, canvas_y)`, automatically nesting it
    /// inside a `Panel` if dropped over one, snapping to grid, and selecting the new widget.
    pub fn add_widget_at(&mut self, kind: WidgetKind, canvas_x: f32, canvas_y: f32) -> String {
        self.push_undo_snapshot();

        let id = self.next_unique_id(kind);
        let (def_w, def_h) = kind.default_size();

        // Find deepest container (Panel) under the drop point, defaulting to root Window.
        let (container_id, parent_origin_x, parent_origin_y, parent_w, parent_h) =
            find_container_at(&self.design.root, canvas_x, canvas_y, 0.0, 0.0).unwrap_or_else(
                || {
                    (
                        self.design.root.id.clone(),
                        0.0,
                        0.0,
                        self.design.root.width,
                        self.design.root.height,
                    )
                },
            );

        let mut local_x = (canvas_x - parent_origin_x - def_w * 0.5).max(0.0);
        let mut local_y = (canvas_y - parent_origin_y - def_h * 0.5).max(0.0);

        if self.design.snap_to_grid {
            local_x = snap_to_grid(local_x, self.design.grid_size);
            local_y = snap_to_grid(local_y, self.design.grid_size);
        }

        local_x = local_x.clamp(0.0, (parent_w - def_w).max(0.0));
        local_y = local_y.clamp(0.0, (parent_h - def_h).max(0.0));

        let node = WidgetNode::new(id.clone(), kind, local_x, local_y);
        if let Some(container) = self.find_widget_mut(&container_id) {
            container.children.push(node);
        } else {
            self.design.root.children.push(node);
        }

        self.selected_id = Some(id.clone());
        id
    }

    /// Inserts a widget at a clean staggered position (used when double-clicking Toolbox items).
    pub fn quick_add_widget(&mut self, kind: WidgetKind) -> String {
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
        let Some(id) = self.selected_id.clone() else {
            return Ok(false);
        };
        if id == self.design.root.id {
            return Err(DesignerError::CannotDeleteRoot);
        }
        self.delete_widget(&id)?;
        Ok(true)
    }

    /// Clones the selected non-root widget with fresh unique IDs, offset by `2 * grid_size`.
    pub fn duplicate_selected(&mut self) -> Option<String> {
        let id = self.selected_id.clone()?;
        if id == self.design.root.id {
            return None;
        }
        let mut cloned = self.find_widget(&id)?.clone();
        let offset = (self.design.grid_size * 2.0).max(16.0);
        cloned.x += offset;
        cloned.y += offset;

        let mut existing = HashSet::new();
        collect_ids(&self.design.root, &mut existing);
        assign_unique_ids_recursive(&mut cloned, &mut existing);
        let new_id = cloned.id.clone();

        self.push_undo_snapshot();
        if !insert_sibling_after(&mut self.design.root, &id, cloned) {
            return None;
        }
        self.selected_id = Some(new_id.clone());
        Some(new_id)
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
        if self.selected_id.as_deref() == Some(old_id) {
            self.selected_id = Some(trimmed.to_string());
        }
        Ok(())
    }

    /// Moves a widget from a drag-start local position `(start_x, start_y)` by `(dx, dy)`,
    /// applying smart sibling alignment guides and optional grid snapping.
    pub fn move_widget_from(
        &mut self,
        id: &str,
        start_local_x: f32,
        start_local_y: f32,
        dx: f32,
        dy: f32,
    ) -> Vec<SnapGuide> {
        if id == self.design.root.id {
            return Vec::new();
        }

        let Some(parent_bounds) = self.find_parent_bounds(id) else {
            return Vec::new();
        };
        let Some((w, h)) = self.find_widget(id).map(|n| (n.width, n.height)) else {
            return Vec::new();
        };

        let mut target_x = start_local_x + dx;
        let mut target_y = start_local_y + dy;

        if self.design.snap_to_grid {
            target_x = snap_to_grid(target_x, self.design.grid_size);
            target_y = snap_to_grid(target_y, self.design.grid_size);
        }

        // Compute smart alignment guides against siblings in the same container.
        let sibling_rects = self.sibling_local_rects(id);
        let (snapped_x, snapped_y, guides) = compute_alignment_snaps(
            target_x,
            target_y,
            w,
            h,
            &sibling_rects,
            parent_bounds.x,
            parent_bounds.y,
        );

        let clamped_x = snapped_x.clamp(0.0, (parent_bounds.width - w).max(0.0));
        let clamped_y = snapped_y.clamp(0.0, (parent_bounds.height - h).max(0.0));

        if let Some(widget) = self.find_widget_mut(id) {
            widget.x = clamped_x;
            widget.y = clamped_y;
            self.dirty = true;
        }

        guides
    }

    /// Nudges the selected non-root widget by `(dx, dy)` pixels (e.g. arrow keys).
    pub fn nudge_selected(&mut self, dx: f32, dy: f32) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        let Some(parent_bounds) = self.find_parent_bounds(&id) else {
            return false;
        };
        self.push_undo_snapshot();
        if let Some(widget) = self.find_widget_mut(&id) {
            widget.x = (widget.x + dx).clamp(0.0, (parent_bounds.width - widget.width).max(0.0));
            widget.y = (widget.y + dy).clamp(0.0, (parent_bounds.height - widget.height).max(0.0));
            return true;
        }
        false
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
        reorder_child_recursive(&mut self.design.root, &id, true)
    }

    pub fn send_selected_to_back(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        if id == self.design.root.id {
            return false;
        }
        self.push_undo_snapshot();
        reorder_child_recursive(&mut self.design.root, &id, false)
    }

    pub fn center_selected_horizontally(&mut self) -> bool {
        let Some(id) = self.selected_id.clone() else {
            return false;
        };
        let Some(parent) = self.find_parent_bounds(&id) else {
            return false;
        };
        let snap = self.design.snap_to_grid;
        let grid = self.design.grid_size;
        self.push_undo_snapshot();
        if let Some(widget) = self.find_widget_mut(&id) {
            let mut target = ((parent.width - widget.width) * 0.5).max(0.0);
            if snap {
                target = snap_to_grid(target, grid);
            }
            widget.x = target;
            return true;
        }
        false
    }

    fn sibling_local_rects(&self, id: &str) -> Vec<CanvasRect> {
        let mut out = Vec::new();
        collect_sibling_rects(&self.design.root, id, &mut out);
        out
    }
}

fn compute_alignment_snaps(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    siblings: &[CanvasRect],
    parent_origin_x: f32,
    parent_origin_y: f32,
) -> (f32, f32, Vec<SnapGuide>) {
    let mut best_x = x;
    let mut best_dx = ALIGN_SNAP_THRESHOLD + 1.0;
    let mut guide_x: Option<f32> = None;

    let mut best_y = y;
    let mut best_dy = ALIGN_SNAP_THRESHOLD + 1.0;
    let mut guide_y: Option<f32> = None;

    for sib in siblings {
        let x_candidates = [
            (sib.x, sib.x),                             // left -> left
            (sib.right() - w, sib.right()),             // right -> right
            (sib.center_x() - w * 0.5, sib.center_x()), // center -> center
            (sib.right(), sib.right()),                 // left -> sibling right
            (sib.x - w, sib.x),                         // right -> sibling left
        ];
        for (cand_x, line_x) in x_candidates {
            let diff = (cand_x - x).abs();
            if diff <= ALIGN_SNAP_THRESHOLD && diff < best_dx {
                best_dx = diff;
                best_x = cand_x;
                guide_x = Some(parent_origin_x + line_x);
            }
        }

        let y_candidates = [
            (sib.y, sib.y),                             // top -> top
            (sib.bottom() - h, sib.bottom()),           // bottom -> bottom
            (sib.center_y() - h * 0.5, sib.center_y()), // center -> center
            (sib.bottom(), sib.bottom()),               // top -> sibling bottom
            (sib.y - h, sib.y),                         // bottom -> sibling top
        ];
        for (cand_y, line_y) in y_candidates {
            let diff = (cand_y - y).abs();
            if diff <= ALIGN_SNAP_THRESHOLD && diff < best_dy {
                best_dy = diff;
                best_y = cand_y;
                guide_y = Some(parent_origin_y + line_y);
            }
        }
    }

    let mut guides = Vec::new();
    if let Some(gx) = guide_x {
        guides.push(SnapGuide::Vertical(gx));
    }
    if let Some(gy) = guide_y {
        guides.push(SnapGuide::Horizontal(gy));
    }

    (best_x, best_y, guides)
}

fn find_node_recursive<'a>(node: &'a WidgetNode, id: &str) -> Option<&'a WidgetNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_recursive(child, id) {
            return Some(found);
        }
    }
    None
}

fn find_node_mut_recursive<'a>(node: &'a mut WidgetNode, id: &str) -> Option<&'a mut WidgetNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_node_mut_recursive(child, id) {
            return Some(found);
        }
    }
    None
}

fn find_canvas_rect_recursive(
    node: &WidgetNode,
    id: &str,
    origin_x: f32,
    origin_y: f32,
) -> Option<CanvasRect> {
    let rect = CanvasRect {
        x: origin_x + node.x,
        y: origin_y + node.y,
        width: node.width,
        height: node.height,
    };
    if node.id == id {
        return Some(rect);
    }
    for child in &node.children {
        if let Some(found) = find_canvas_rect_recursive(child, id, rect.x, rect.y) {
            return Some(found);
        }
    }
    None
}

fn find_parent_bounds_recursive(
    parent: &WidgetNode,
    target_id: &str,
    origin_x: f32,
    origin_y: f32,
) -> Option<CanvasRect> {
    let parent_origin_x = origin_x + parent.x;
    let parent_origin_y = origin_y + parent.y;

    for child in &parent.children {
        if child.id == target_id {
            return Some(CanvasRect {
                x: parent_origin_x,
                y: parent_origin_y,
                width: parent.width,
                height: parent.height,
            });
        }
        if let Some(found) =
            find_parent_bounds_recursive(child, target_id, parent_origin_x, parent_origin_y)
        {
            return Some(found);
        }
    }
    None
}

fn hit_test_children(
    parent: &WidgetNode,
    px: f32,
    py: f32,
    origin_x: f32,
    origin_y: f32,
) -> Option<String> {
    // Iterate in reverse so topmost (last drawn) children win hit-tests.
    for child in parent.children.iter().rev() {
        let gx = origin_x + child.x;
        let gy = origin_y + child.y;
        let rect = CanvasRect {
            x: gx,
            y: gy,
            width: child.width,
            height: child.height,
        };
        if rect.contains(px, py) {
            if let Some(nested) = hit_test_children(child, px, py, gx, gy) {
                return Some(nested);
            }
            return Some(child.id.clone());
        }
    }
    None
}

fn find_container_at(
    parent: &WidgetNode,
    px: f32,
    py: f32,
    origin_x: f32,
    origin_y: f32,
) -> Option<(String, f32, f32, f32, f32)> {
    for child in parent.children.iter().rev() {
        if !child.kind.is_container() {
            continue;
        }
        let gx = origin_x + child.x;
        let gy = origin_y + child.y;
        let rect = CanvasRect {
            x: gx,
            y: gy,
            width: child.width,
            height: child.height,
        };
        if rect.contains(px, py) {
            if let Some(deeper) = find_container_at(child, px, py, gx, gy) {
                return Some(deeper);
            }
            return Some((child.id.clone(), gx, gy, child.width, child.height));
        }
    }
    None
}

fn collect_ids(node: &WidgetNode, set: &mut HashSet<String>) {
    set.insert(node.id.clone());
    for child in &node.children {
        collect_ids(child, set);
    }
}

fn assign_unique_ids_recursive(node: &mut WidgetNode, existing: &mut HashSet<String>) {
    let prefix = node.kind.id_prefix();
    let mut idx = 1usize;
    loop {
        let candidate = format!("{prefix}_{idx}");
        if !existing.contains(&candidate) {
            existing.insert(candidate.clone());
            node.id = candidate;
            break;
        }
        idx += 1;
    }
    for child in &mut node.children {
        assign_unique_ids_recursive(child, existing);
    }
}

fn collect_outline(node: &WidgetNode, depth: usize, out: &mut Vec<WidgetOutlineEntry>) {
    out.push(WidgetOutlineEntry {
        id: node.id.clone(),
        kind: node.kind,
        text: node.text.clone(),
        depth,
    });
    for child in &node.children {
        collect_outline(child, depth + 1, out);
    }
}

fn remove_node_recursive(parent: &mut WidgetNode, id: &str) -> bool {
    if let Some(pos) = parent.children.iter().position(|c| c.id == id) {
        parent.children.remove(pos);
        return true;
    }
    for child in &mut parent.children {
        if remove_node_recursive(child, id) {
            return true;
        }
    }
    false
}

fn insert_sibling_after(parent: &mut WidgetNode, target_id: &str, new_node: WidgetNode) -> bool {
    if let Some(pos) = parent.children.iter().position(|c| c.id == target_id) {
        parent.children.insert(pos + 1, new_node);
        return true;
    }
    for child in &mut parent.children {
        if insert_sibling_after(child, target_id, new_node.clone()) {
            return true;
        }
    }
    false
}

fn reorder_child_recursive(parent: &mut WidgetNode, id: &str, to_front: bool) -> bool {
    if let Some(pos) = parent.children.iter().position(|c| c.id == id) {
        let item = parent.children.remove(pos);
        if to_front {
            parent.children.push(item);
        } else {
            parent.children.insert(0, item);
        }
        return true;
    }
    for child in &mut parent.children {
        if reorder_child_recursive(child, id, to_front) {
            return true;
        }
    }
    false
}

fn collect_sibling_rects(parent: &WidgetNode, target_id: &str, out: &mut Vec<CanvasRect>) -> bool {
    if parent.children.iter().any(|c| c.id == target_id) {
        for child in &parent.children {
            if child.id != target_id {
                out.push(CanvasRect {
                    x: child.x,
                    y: child.y,
                    width: child.width,
                    height: child.height,
                });
            }
        }
        return true;
    }
    for child in &parent.children {
        if collect_sibling_rects(child, target_id, out) {
            return true;
        }
    }
    false
}

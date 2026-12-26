//! Tree traversal, hit-testing, alignment snapping, z-order & reparenting helpers for `DesignerDocument`.

use super::layout::{CanvasRect, SnapGuide, WidgetOutlineEntry};
use super::ALIGN_SNAP_THRESHOLD;
use crate::schema::{WidgetKind, WidgetNode};
use std::collections::{HashMap, HashSet};

pub(super) fn nearest_track(tracks: &[(f32, f32)], pos: f32) -> usize {
    for (idx, &(start, size)) in tracks.iter().enumerate() {
        if pos <= start + size {
            return idx;
        }
    }
    tracks.len().saturating_sub(1)
}

pub(super) fn compute_alignment_snaps(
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
            (sib.x, sib.x),
            (sib.right() - w, sib.right()),
            (sib.center_x() - w * 0.5, sib.center_x()),
            (sib.right(), sib.right()),
            (sib.x - w, sib.x),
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
            (sib.y, sib.y),
            (sib.bottom() - h, sib.bottom()),
            (sib.center_y() - h * 0.5, sib.center_y()),
            (sib.bottom(), sib.bottom()),
            (sib.y - h, sib.y),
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

pub(super) fn find_node_recursive<'a>(node: &'a WidgetNode, id: &str) -> Option<&'a WidgetNode> {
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

pub(super) fn find_node_mut_recursive<'a>(
    node: &'a mut WidgetNode,
    id: &str,
) -> Option<&'a mut WidgetNode> {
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

pub(super) fn find_parent_id_recursive(parent: &WidgetNode, target_id: &str) -> Option<String> {
    for child in &parent.children {
        if child.id == target_id {
            return Some(parent.id.clone());
        }
        if let Some(found) = find_parent_id_recursive(child, target_id) {
            return Some(found);
        }
    }
    None
}

pub(super) fn hit_test_with_rects(
    parent: &WidgetNode,
    rects: &HashMap<String, CanvasRect>,
    px: f32,
    py: f32,
) -> Option<String> {
    for child in parent.children.iter().rev() {
        if !child.style.visible {
            continue;
        }
        if let Some(&rect) = rects.get(&child.id) {
            if rect.contains(px, py) {
                if let Some(nested) = hit_test_with_rects(child, rects, px, py) {
                    return Some(nested);
                }
                return Some(child.id.clone());
            }
        }
    }
    None
}

pub(super) fn find_container_with_rects(
    parent: &WidgetNode,
    rects: &HashMap<String, CanvasRect>,
    px: f32,
    py: f32,
) -> Option<(String, CanvasRect, WidgetKind)> {
    for child in parent.children.iter().rev() {
        if !child.kind.is_container() {
            continue;
        }
        if let Some(&rect) = rects.get(&child.id) {
            if rect.contains(px, py) {
                if let Some(deeper) = find_container_with_rects(child, rects, px, py) {
                    return Some(deeper);
                }
                return Some((child.id.clone(), rect, child.kind));
            }
        }
    }
    None
}

pub(super) fn collect_ids(node: &WidgetNode, set: &mut HashSet<String>) {
    set.insert(node.id.clone());
    for child in &node.children {
        collect_ids(child, set);
    }
}

pub(super) fn assign_unique_ids_recursive(node: &mut WidgetNode, existing: &mut HashSet<String>) {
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

pub(super) fn collect_outline(node: &WidgetNode, depth: usize, out: &mut Vec<WidgetOutlineEntry>) {
    out.push(WidgetOutlineEntry {
        id: node.id.clone(),
        kind: node.kind,
        text: node.text.clone(),
        depth,
        locked: node.locked,
        visible: node.style.visible,
        tab_index: node.tab_index,
    });
    for child in &node.children {
        collect_outline(child, depth + 1, out);
    }
}

pub(super) fn collect_focusable_ids(
    node: &WidgetNode,
    rects: &HashMap<String, CanvasRect>,
    out: &mut Vec<(String, f32, f32)>,
) {
    let is_focusable = matches!(
        node.kind,
        WidgetKind::Button
            | WidgetKind::ToggleButton
            | WidgetKind::LinkButton
            | WidgetKind::TextBox
            | WidgetKind::TextArea
            | WidgetKind::PasswordBox
            | WidgetKind::NumericUpDown
            | WidgetKind::CheckBox
            | WidgetKind::RadioButton
            | WidgetKind::ToggleSwitch
            | WidgetKind::ComboBox
            | WidgetKind::DatePicker
            | WidgetKind::Slider
            | WidgetKind::ListBox
            | WidgetKind::TreeView
    );
    if is_focusable && node.style.visible {
        if let Some(r) = rects.get(&node.id) {
            out.push((node.id.clone(), r.x, r.y));
        }
    }
    for child in &node.children {
        collect_focusable_ids(child, rects, out);
    }
}

pub(super) fn step_child_z_order_recursive(
    parent: &mut WidgetNode,
    id: &str,
    delta: isize,
) -> bool {
    if let Some(pos) = parent.children.iter().position(|c| c.id == id) {
        let len = parent.children.len();
        let target = (pos as isize + delta).clamp(0, len.saturating_sub(1) as isize) as usize;
        if target == pos {
            return false;
        }
        let item = parent.children.remove(pos);
        parent.children.insert(target, item);
        return true;
    }
    for child in &mut parent.children {
        if step_child_z_order_recursive(child, id, delta) {
            return true;
        }
    }
    false
}

pub(super) fn remove_node_recursive(parent: &mut WidgetNode, id: &str) -> bool {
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

pub(super) fn insert_sibling_after(
    parent: &mut WidgetNode,
    target_id: &str,
    new_node: WidgetNode,
) -> bool {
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

pub(super) fn reorder_child_recursive(parent: &mut WidgetNode, id: &str, to_front: bool) -> bool {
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

pub(super) fn extract_node_recursive(parent: &mut WidgetNode, id: &str) -> Option<WidgetNode> {
    if let Some(pos) = parent.children.iter().position(|c| c.id == id) {
        return Some(parent.children.remove(pos));
    }
    for child in &mut parent.children {
        if let Some(found) = extract_node_recursive(child, id) {
            return Some(found);
        }
    }
    None
}

pub(super) fn find_drop_container_recursive(
    parent: &WidgetNode,
    rects: &HashMap<String, CanvasRect>,
    excluded: &HashSet<String>,
    px: f32,
    py: f32,
) -> Option<(String, CanvasRect)> {
    for child in parent.children.iter().rev() {
        if excluded.contains(&child.id) || !child.kind.is_container() {
            continue;
        }
        if let Some(&rect) = rects.get(&child.id) {
            if rect.contains(px, py) {
                if let Some(deeper) = find_drop_container_recursive(child, rects, excluded, px, py)
                {
                    return Some(deeper);
                }
                return Some((child.id.clone(), rect));
            }
        }
    }
    None
}

pub(super) fn collect_sibling_rects(
    parent: &WidgetNode,
    target_id: &str,
    excluding: &HashSet<&str>,
    out: &mut Vec<CanvasRect>,
) -> bool {
    if parent.children.iter().any(|c| c.id == target_id) {
        for child in &parent.children {
            if !excluding.contains(child.id.as_str()) {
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
        if collect_sibling_rects(child, target_id, excluding, out) {
            return true;
        }
    }
    false
}

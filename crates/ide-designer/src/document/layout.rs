//! Canvas geometry types (`CanvasRect`, `ResizeHandle`, `AlignOp`, `SnapGuide`) and responsive layout solver.

use crate::schema::{DockMode, Orientation, WidgetKind, WidgetNode};
use std::collections::HashMap;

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

    pub fn intersects(self, other: Self) -> bool {
        self.x <= other.right()
            && self.right() >= other.x
            && self.y <= other.bottom()
            && self.bottom() >= other.y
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

/// Alignment and distribution actions offered in the Designer v2 toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignOp {
    Left,
    CenterH,
    Right,
    Top,
    MiddleV,
    Bottom,
    DistributeH,
    DistributeV,
    SameWidth,
    SameHeight,
    SameSize,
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
    pub locked: bool,
    pub visible: bool,
    pub tab_index: Option<u32>,
}

/// Computes the rendered canvas rectangle for every widget in `design` (handling nested
/// `Panel`, `StackPanel`, `Grid`, and `DockMode` cleanly so rendering and hit-testing match).
pub fn compute_layout_rects(root: &WidgetNode) -> HashMap<String, CanvasRect> {
    let mut map = HashMap::new();
    let root_rect = CanvasRect {
        x: 0.0,
        y: 0.0,
        width: root.width,
        height: root.height,
    };
    map.insert(root.id.clone(), root_rect);
    layout_children_into(root, root_rect, &mut map);
    map
}

fn layout_children_into(
    parent: &WidgetNode,
    parent_rect: CanvasRect,
    out: &mut HashMap<String, CanvasRect>,
) {
    match parent.kind {
        WidgetKind::StackPanel => {
            let sp = &parent.layout_props.stack_panel;
            let pad = sp.padding.max(0.0);
            let spacing = sp.spacing.max(0.0);
            let mut cursor_x = parent_rect.x + pad;
            let mut cursor_y = parent_rect.y + pad;
            let inner_w = (parent_rect.width - pad * 2.0).max(16.0);
            let inner_h = (parent_rect.height - pad * 2.0).max(16.0);

            for child in &parent.children {
                let m = child.layout_props.margin;
                let rect = match sp.orientation {
                    Orientation::Vertical => {
                        let w = (inner_w - m[0] - m[2]).min(child.width.max(inner_w - m[0] - m[2]));
                        let h = child.height.max(16.0);
                        let r = CanvasRect {
                            x: cursor_x + m[0],
                            y: cursor_y + m[1],
                            width: w.max(20.0),
                            height: h,
                        };
                        cursor_y += m[1] + h + m[3] + spacing;
                        r
                    }
                    Orientation::Horizontal => {
                        let w = child.width.max(20.0);
                        let h =
                            (inner_h - m[1] - m[3]).min(child.height.max(inner_h - m[1] - m[3]));
                        let r = CanvasRect {
                            x: cursor_x + m[0],
                            y: cursor_y + m[1],
                            width: w,
                            height: h.max(16.0),
                        };
                        cursor_x += m[0] + w + m[2] + spacing;
                        r
                    }
                };
                out.insert(child.id.clone(), rect);
                layout_children_into(child, rect, out);
            }
        }
        WidgetKind::Grid => {
            let gp = &parent.layout_props.grid;
            let pad = 6.0;
            let row_sp = gp.row_spacing.max(0.0);
            let col_sp = gp.col_spacing.max(0.0);
            let row_tracks =
                resolve_grid_tracks(&gp.rows, (parent_rect.height - pad * 2.0).max(20.0), row_sp);
            let col_tracks = resolve_grid_tracks(
                &gp.columns,
                (parent_rect.width - pad * 2.0).max(20.0),
                col_sp,
            );

            for child in &parent.children {
                let r_idx = child
                    .layout_props
                    .grid_row
                    .min(row_tracks.len().saturating_sub(1));
                let c_idx = child
                    .layout_props
                    .grid_col
                    .min(col_tracks.len().saturating_sub(1));
                let (ry, rh) = row_tracks
                    .get(r_idx)
                    .copied()
                    .unwrap_or((0.0, child.height));
                let (cx, cw) = col_tracks.get(c_idx).copied().unwrap_or((0.0, child.width));
                let m = child.layout_props.margin;
                let rect = CanvasRect {
                    x: parent_rect.x + pad + cx + m[0],
                    y: parent_rect.y + pad + ry + m[1],
                    width: (cw - m[0] - m[2]).max(20.0),
                    height: (rh - m[1] - m[3]).max(16.0),
                };
                out.insert(child.id.clone(), rect);
                layout_children_into(child, rect, out);
            }
        }
        WidgetKind::Window
        | WidgetKind::Panel
        | WidgetKind::GroupBox
        | WidgetKind::ScrollViewer
        | WidgetKind::TabControl
        | WidgetKind::Card => {
            let content_rect = match parent.kind {
                WidgetKind::GroupBox => CanvasRect {
                    x: parent_rect.x,
                    y: parent_rect.y + 18.0,
                    width: parent_rect.width,
                    height: (parent_rect.height - 18.0).max(16.0),
                },
                WidgetKind::TabControl => CanvasRect {
                    x: parent_rect.x,
                    y: parent_rect.y + 26.0,
                    width: parent_rect.width,
                    height: (parent_rect.height - 26.0).max(16.0),
                },
                WidgetKind::Card => CanvasRect {
                    x: parent_rect.x + 10.0,
                    y: parent_rect.y + 34.0,
                    width: (parent_rect.width - 20.0).max(16.0),
                    height: (parent_rect.height - 44.0).max(16.0),
                },
                _ => parent_rect,
            };
            let mut rem = content_rect;
            for child in &parent.children {
                let m = child.layout_props.margin;
                let rect = match child.layout_props.dock {
                    DockMode::None => CanvasRect {
                        x: content_rect.x + child.x,
                        y: content_rect.y + child.y,
                        width: child.width,
                        height: child.height,
                    },
                    DockMode::Top => {
                        let h = child.height.min(rem.height).max(16.0);
                        let r = CanvasRect {
                            x: rem.x + m[0],
                            y: rem.y + m[1],
                            width: (rem.width - m[0] - m[2]).max(20.0),
                            height: (h - m[1] - m[3]).max(16.0),
                        };
                        rem.y += h;
                        rem.height = (rem.height - h).max(0.0);
                        r
                    }
                    DockMode::Bottom => {
                        let h = child.height.min(rem.height).max(16.0);
                        let r = CanvasRect {
                            x: rem.x + m[0],
                            y: rem.bottom() - h + m[1],
                            width: (rem.width - m[0] - m[2]).max(20.0),
                            height: (h - m[1] - m[3]).max(16.0),
                        };
                        rem.height = (rem.height - h).max(0.0);
                        r
                    }
                    DockMode::Left => {
                        let w = child.width.min(rem.width).max(20.0);
                        let r = CanvasRect {
                            x: rem.x + m[0],
                            y: rem.y + m[1],
                            width: (w - m[0] - m[2]).max(20.0),
                            height: (rem.height - m[1] - m[3]).max(16.0),
                        };
                        rem.x += w;
                        rem.width = (rem.width - w).max(0.0);
                        r
                    }
                    DockMode::Right => {
                        let w = child.width.min(rem.width).max(20.0);
                        let r = CanvasRect {
                            x: rem.right() - w + m[0],
                            y: rem.y + m[1],
                            width: (w - m[0] - m[2]).max(20.0),
                            height: (rem.height - m[1] - m[3]).max(16.0),
                        };
                        rem.width = (rem.width - w).max(0.0);
                        r
                    }
                    DockMode::Fill => CanvasRect {
                        x: rem.x + m[0],
                        y: rem.y + m[1],
                        width: (rem.width - m[0] - m[2]).max(20.0),
                        height: (rem.height - m[1] - m[3]).max(16.0),
                    },
                };
                out.insert(child.id.clone(), rect);
                layout_children_into(child, rect, out);
            }
        }
        _ => {}
    }
}

/// Resolves Avalonia/CSS-style grid track definitions (`"Auto"`, `"*"`, `"2*"`, `"100"`, `"100px"`)
/// into `(offset, size)` segments along one axis.
pub fn resolve_grid_tracks(tracks: &[String], total: f32, spacing: f32) -> Vec<(f32, f32)> {
    let count = tracks.len().max(1);
    let total_spacing = spacing * (count.saturating_sub(1) as f32);
    let usable = (total - total_spacing).max(20.0);

    let mut fixed_sum = 0.0_f32;
    let mut star_sum = 0.0_f32;
    let mut parsed = Vec::with_capacity(count);

    if tracks.is_empty() {
        return vec![(0.0, usable)];
    }

    for raw in tracks {
        let t = raw.trim();
        if t.eq_ignore_ascii_case("auto") {
            let px = 40.0_f32;
            fixed_sum += px;
            parsed.push((true, px));
        } else if let Some(star_prefix) = t.strip_suffix('*') {
            let weight = if star_prefix.is_empty() {
                1.0
            } else {
                star_prefix.trim().parse::<f32>().unwrap_or(1.0).max(0.1)
            };
            star_sum += weight;
            parsed.push((false, weight));
        } else {
            let num_str = t.strip_suffix("px").unwrap_or(t).trim();
            let px = num_str.parse::<f32>().unwrap_or(60.0).max(16.0);
            fixed_sum += px;
            parsed.push((true, px));
        }
    }

    let rem_for_stars = (usable - fixed_sum).max(0.0);
    let mut out = Vec::with_capacity(count);
    let mut cursor = 0.0_f32;

    for (is_fixed, val) in parsed {
        let size = if is_fixed {
            val
        } else if star_sum > 0.0 {
            rem_for_stars * (val / star_sum)
        } else {
            usable / (count as f32)
        };
        let clamped = size.max(16.0);
        out.push((cursor, clamped));
        cursor += clamped + spacing;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_rect_geometry_and_resize_handles() {
        let a = CanvasRect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 40.0,
        };
        assert_eq!(a.right(), 110.0);
        assert_eq!(a.bottom(), 60.0);
        assert_eq!(a.center_x(), 60.0);
        assert_eq!(a.center_y(), 40.0);
        assert!(a.contains(10.0, 20.0));
        assert!(a.contains(110.0, 60.0));
        assert!(!a.contains(111.0, 40.0));

        let overlapping = CanvasRect {
            x: 50.0,
            y: 40.0,
            width: 80.0,
            height: 50.0,
        };
        let disjoint = CanvasRect {
            x: 200.0,
            y: 200.0,
            width: 20.0,
            height: 20.0,
        };
        assert!(a.intersects(overlapping));
        assert!(!a.intersects(disjoint));

        assert_eq!(ResizeHandle::ALL.len(), 8);
        assert_eq!(ResizeHandle::NorthWest.normalized_pos(), (0.0, 0.0));
        assert_eq!(ResizeHandle::SouthEast.normalized_pos(), (1.0, 1.0));
    }

    #[test]
    fn resolves_mixed_fixed_star_and_auto_grid_tracks() {
        let tracks = vec!["100".into(), "1*".into(), "2*".into()];
        // Total 420, spacing 10 => 2 gaps = 20, fixed = 100, remaining = 300 => 1*=100, 2*=200
        let resolved = resolve_grid_tracks(&tracks, 420.0, 10.0);
        assert_eq!(resolved.len(), 3);
        assert!((resolved[0].0 - 0.0).abs() < 0.01);
        assert!((resolved[0].1 - 100.0).abs() < 0.01);
        assert!((resolved[1].0 - 110.0).abs() < 0.01);
        assert!((resolved[1].1 - 100.0).abs() < 0.01);
        assert!((resolved[2].0 - 220.0).abs() < 0.01);
        assert!((resolved[2].1 - 200.0).abs() < 0.01);

        // Empty track list falls back to a single full-size track
        let fallback = resolve_grid_tracks(&[], 300.0, 8.0);
        assert_eq!(fallback, vec![(0.0, 300.0)]);
    }

    #[test]
    fn computes_stack_panel_and_grid_child_layout_rects() {
        let mut root = WidgetNode::new("root", WidgetKind::Window, 0.0, 0.0);
        root.width = 600.0;
        root.height = 400.0;

        let mut stack = WidgetNode::new("stk_main", WidgetKind::StackPanel, 20.0, 20.0);
        stack.width = 200.0;
        stack.height = 200.0;
        stack.layout_props.stack_panel.orientation = Orientation::Vertical;
        stack.layout_props.stack_panel.padding = 10.0;
        stack.layout_props.stack_panel.spacing = 8.0;
        let mut b1 = WidgetNode::new("btn_1", WidgetKind::Button, 0.0, 0.0);
        b1.height = 30.0;
        let mut b2 = WidgetNode::new("btn_2", WidgetKind::Button, 0.0, 0.0);
        b2.height = 40.0;
        stack.children.push(b1);
        stack.children.push(b2);
        root.children.push(stack);

        let mut grid = WidgetNode::new("grd_main", WidgetKind::Grid, 240.0, 20.0);
        grid.width = 212.0;
        grid.height = 120.0;
        grid.layout_props.grid.row_spacing = 0.0;
        grid.layout_props.grid.col_spacing = 0.0;
        grid.layout_props.grid.columns = vec!["1*".into(), "1*".into()];
        grid.layout_props.grid.rows = vec!["1*".into()];
        let mut cell0 = WidgetNode::new("lbl_c0", WidgetKind::Label, 0.0, 0.0);
        cell0.layout_props.grid_col = 0;
        let mut cell1 = WidgetNode::new("lbl_c1", WidgetKind::Label, 0.0, 0.0);
        cell1.layout_props.grid_col = 1;
        grid.children.push(cell0);
        grid.children.push(cell1);
        root.children.push(grid);

        let rects = compute_layout_rects(&root);
        let r_b1 = rects["btn_1"];
        let r_b2 = rects["btn_2"];
        assert!((r_b1.x - 30.0).abs() < 0.01);
        assert!((r_b1.y - 30.0).abs() < 0.01);
        assert!((r_b2.y - (30.0 + 30.0 + 8.0)).abs() < 0.01);

        let r_c0 = rects["lbl_c0"];
        let r_c1 = rects["lbl_c1"];
        // grid width 212 - 2*6 pad = 200 => each 1* column is 100
        assert!((r_c0.width - 100.0).abs() < 0.01);
        assert!((r_c1.x - (r_c0.x + 100.0)).abs() < 0.01);
    }
}

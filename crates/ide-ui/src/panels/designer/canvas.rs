//! Interactive designer canvas: pointer selection, marquee, drag/drop, resize handles, snap guides & context menus.

use super::paint::{color32, paint_widget_recursive};
use super::*;

/// Returns `true` when the user double-clicked a widget to jump directly to its event handler code.
pub(super) fn render_interactive_canvas(
    ui: &mut Ui,
    doc: &mut DesignerDocument,
    state: &mut DesignerCanvasState,
    theme_mode: ThemeMode,
    palette: &ThemePalette,
) -> bool {
    let mut double_click_generate = false;
    let zoom = doc.zoom;
    let form_w = doc.design.root.width * zoom;
    let form_h = doc.design.root.height * zoom;
    let title_h = TITLE_BAR_HEIGHT * zoom;

    let desired_size = Vec2::new(
        (form_w + CANVAS_PADDING * 2.0).max(ui.available_width()),
        (form_h + title_h + CANVAS_PADDING * 2.0).max(ui.available_height()),
    );

    let (canvas_rect, response) = ui.allocate_exact_size(desired_size, Sense::click_and_drag());
    let painter = ui.painter_at(canvas_rect);

    let form_origin = Pos2::new(
        canvas_rect.min.x + CANVAS_PADDING,
        canvas_rect.min.y + CANVAS_PADDING + title_h,
    );
    let form_surface_rect = Rect::from_min_size(form_origin, Vec2::new(form_w, form_h));
    let title_bar_rect = Rect::from_min_size(
        Pos2::new(form_origin.x, form_origin.y - title_h),
        Vec2::new(form_w, title_h),
    );
    let outer_window_rect = title_bar_rect.union(form_surface_rect);

    let to_screen = |cx: f32, cy: f32| -> Pos2 {
        Pos2::new(form_origin.x + cx * zoom, form_origin.y + cy * zoom)
    };
    let to_canvas = |sp: Pos2| -> Pos2 {
        Pos2::new((sp.x - form_origin.x) / zoom, (sp.y - form_origin.y) / zoom)
    };

    let layout_rects = compute_layout_rects(&doc.design.root);

    // 1. Draw window drop shadow, title bar, and interior form surface.
    let shadow_rect = outer_window_rect.translate(Vec2::new(4.0, 6.0));
    painter.rect_filled(
        shadow_rect,
        CornerRadius::same(6),
        Color32::from_black_alpha(70),
    );

    let (title_bg, surface_bg, border_col, grid_col, text_col) = if theme_mode.is_light() {
        (
            Color32::from_rgb(232, 236, 244),
            Color32::from_rgb(248, 249, 252),
            Color32::from_rgb(176, 184, 198),
            Color32::from_rgb(220, 224, 234),
            Color32::from_rgb(30, 34, 42),
        )
    } else {
        (
            Color32::from_rgb(42, 47, 58),
            Color32::from_rgb(31, 35, 43),
            Color32::from_rgb(68, 76, 92),
            Color32::from_rgb(46, 52, 64),
            Color32::from_rgb(226, 230, 238),
        )
    };

    painter.rect_filled(outer_window_rect, CornerRadius::same(4), surface_bg);
    painter.rect_filled(title_bar_rect, CornerRadius::same(4), title_bg);

    painter.text(
        Pos2::new(
            title_bar_rect.min.x + 10.0 * zoom,
            title_bar_rect.center().y,
        ),
        Align2::LEFT_CENTER,
        &doc.design.root.text,
        FontId::proportional((13.0 * zoom).clamp(9.0, 20.0)),
        text_col,
    );
    let dot_y = title_bar_rect.center().y;
    let dot_r = (4.5 * zoom).clamp(2.5, 6.5);
    for (idx, col) in [
        Color32::from_rgb(224, 108, 117),
        Color32::from_rgb(229, 192, 123),
        Color32::from_rgb(152, 195, 121),
    ]
    .iter()
    .enumerate()
    {
        let dot_x = title_bar_rect.max.x - (14.0 + idx as f32 * 15.0) * zoom;
        painter.circle_filled(Pos2::new(dot_x, dot_y), dot_r, *col);
    }

    // 2. Draw snap grid inside form surface.
    if doc.show_grid {
        let step = (doc.design.grid_size * zoom).max(4.0);
        let mut gx = form_surface_rect.min.x + step;
        while gx < form_surface_rect.max.x {
            let mut gy = form_surface_rect.min.y + step;
            while gy < form_surface_rect.max.y {
                painter.circle_filled(Pos2::new(gx, gy), 1.0, grid_col);
                gy += step;
            }
            gx += step;
        }
    }

    painter.rect_stroke(
        outer_window_rect,
        CornerRadius::same(4),
        Stroke::new(1.2_f32, border_col),
        StrokeKind::Outside,
    );

    // 2b. Optional Figma/Visual Studio pixel rulers along top & left of the form surface.
    if state.show_rulers {
        let ruler_col = color32(palette.text_muted);
        let tick_stroke = Stroke::new(1.0_f32, ruler_col);
        let ruler_font = FontId::monospace((8.5 * zoom).clamp(7.0, 11.0));
        let top_y = outer_window_rect.min.y - 6.0;
        let left_x = outer_window_rect.min.x - 6.0;
        let step_px = 50.0_f32;
        let mut x = 0.0_f32;
        while x <= doc.design.root.width + 0.5 {
            let sx = form_surface_rect.min.x + x * zoom;
            painter.line_segment(
                [Pos2::new(sx, top_y - 5.0), Pos2::new(sx, top_y)],
                tick_stroke,
            );
            painter.text(
                Pos2::new(sx, top_y - 7.0),
                Align2::CENTER_BOTTOM,
                format!("{}", x as i32),
                ruler_font.clone(),
                ruler_col,
            );
            x += step_px;
        }
        let mut y = 0.0_f32;
        while y <= doc.design.root.height + 0.5 {
            let sy = form_surface_rect.min.y + y * zoom;
            painter.line_segment(
                [Pos2::new(left_x - 5.0, sy), Pos2::new(left_x, sy)],
                tick_stroke,
            );
            painter.text(
                Pos2::new(left_x - 7.0, sy),
                Align2::RIGHT_CENTER,
                format!("{}", y as i32),
                ruler_font.clone(),
                ruler_col,
            );
            y += step_px;
        }
    }

    // 3. Render widget hierarchy using the responsive layout rects.
    for child in &doc.design.root.children {
        paint_widget_recursive(
            &painter,
            child,
            &layout_rects,
            zoom,
            &to_screen,
            doc,
            theme_mode,
            palette,
        );
    }

    // 4. Draw smart alignment guides while dragging.
    let guide_color = Color32::from_rgb(56, 217, 245);
    for guide in &state.active_guides {
        match *guide {
            SnapGuide::Vertical(cx) => {
                let sx = form_origin.x + cx * zoom;
                painter.line_segment(
                    [
                        Pos2::new(sx, form_surface_rect.min.y),
                        Pos2::new(sx, form_surface_rect.max.y),
                    ],
                    Stroke::new(1.0_f32, guide_color),
                );
            }
            SnapGuide::Horizontal(cy) => {
                let sy = form_origin.y + cy * zoom;
                painter.line_segment(
                    [
                        Pos2::new(form_surface_rect.min.x, sy),
                        Pos2::new(form_surface_rect.max.x, sy),
                    ],
                    Stroke::new(1.0_f32, guide_color),
                );
            }
        }
    }

    // 5. Draw selection outlines for ALL selected widgets + 8 resize handles on primary selection.
    let accent = color32(palette.accent);
    if state.show_tab_order {
        for entry in doc.outline_entries() {
            if let Some(tab_idx) = entry.tab_index {
                if let Some(&r) = layout_rects.get(&entry.id) {
                    let badge_pos = to_screen(r.x, r.y);
                    let badge_rect = Rect::from_min_size(badge_pos, egui::vec2(20.0, 16.0));
                    painter.rect_filled(
                        badge_rect,
                        CornerRadius::same(3),
                        Color32::from_rgb(14, 165, 233),
                    );
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{tab_idx}"),
                        egui::FontId::proportional(10.0),
                        Color32::WHITE,
                    );
                }
            }
        }
    }
    for sel_id in &doc.selected_ids {
        if let Some(&r) = layout_rects.get(sel_id) {
            let s_rect = Rect::from_min_max(to_screen(r.x, r.y), to_screen(r.right(), r.bottom()));
            painter.rect_stroke(
                s_rect,
                CornerRadius::ZERO,
                Stroke::new(1.5_f32, accent),
                StrokeKind::Outside,
            );
        }
    }

    let primary_canvas_rect = doc
        .selected_id
        .as_deref()
        .and_then(|id| layout_rects.get(id).copied());

    if let Some(sel_rect) = primary_canvas_rect {
        let sel_screen = Rect::from_min_max(
            to_screen(sel_rect.x, sel_rect.y),
            to_screen(sel_rect.right(), sel_rect.bottom()),
        );
        let is_root = doc.selected_id.as_deref() == Some(doc.design.root.id.as_str());
        for handle in ResizeHandle::ALL {
            if is_root
                && !matches!(
                    handle,
                    ResizeHandle::East | ResizeHandle::South | ResizeHandle::SouthEast
                )
            {
                continue;
            }
            let hr = handle_screen_rect(sel_screen, handle);
            painter.rect_filled(hr, CornerRadius::same(1), Color32::WHITE);
            painter.rect_stroke(
                hr,
                CornerRadius::same(1),
                Stroke::new(1.2_f32, accent),
                StrokeKind::Inside,
            );
        }

        if matches!(
            state.drag_mode,
            DesignerDragMode::Moving { .. } | DesignerDragMode::Resizing { .. }
        ) {
            let badge_text = format!(
                "X: {:.0}, Y: {:.0}  |  {:.0} × {:.0}",
                sel_rect.x, sel_rect.y, sel_rect.width, sel_rect.height
            );
            let badge_pos = Pos2::new(sel_screen.min.x, sel_screen.max.y + 8.0);
            let galley =
                painter.layout_no_wrap(badge_text, FontId::monospace(12.0), Color32::WHITE);
            let badge_bg = Rect::from_min_size(badge_pos, galley.size() + Vec2::new(10.0, 4.0));
            painter.rect_filled(
                badge_bg,
                CornerRadius::same(3),
                Color32::from_rgb(20, 24, 32),
            );
            painter.rect_stroke(
                badge_bg,
                CornerRadius::same(3),
                Stroke::new(1.0_f32, accent),
                StrokeKind::Inside,
            );
            painter.galley(badge_pos + Vec2::new(5.0, 2.0), galley, Color32::WHITE);
        }
    }

    // Highlight target container when dragging widgets over a different parent container.
    if let Some((ref target_id, target_crect)) = state.drop_target_container {
        let target_screen = Rect::from_min_max(
            to_screen(target_crect.x, target_crect.y),
            to_screen(
                target_crect.x + target_crect.width,
                target_crect.y + target_crect.height,
            ),
        );
        let drop_col = Color32::from_rgb(63, 185, 80);
        painter.rect_filled(
            target_screen,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(63, 185, 80, 26),
        );
        painter.rect_stroke(
            target_screen,
            CornerRadius::same(4),
            Stroke::new(2.0_f32, drop_col),
            StrokeKind::Inside,
        );
        let label = format!("↳ {target_id}");
        let galley = painter.layout_no_wrap(label, FontId::monospace(11.0), Color32::WHITE);
        let tag_pos = Pos2::new(target_screen.min.x + 4.0, target_screen.min.y + 4.0);
        let tag_bg = Rect::from_min_size(tag_pos, galley.size() + Vec2::new(8.0, 3.0));
        painter.rect_filled(tag_bg, CornerRadius::same(3), drop_col);
        painter.galley(tag_pos + Vec2::new(4.0, 1.5), galley, Color32::WHITE);
    }

    // Draw active marquee multi-selection rectangle.
    if let DesignerDragMode::Marquee {
        start_canvas,
        current_canvas,
    } = state.drag_mode
    {
        let p1 = to_screen(
            start_canvas.x.min(current_canvas.x),
            start_canvas.y.min(current_canvas.y),
        );
        let p2 = to_screen(
            start_canvas.x.max(current_canvas.x),
            start_canvas.y.max(current_canvas.y),
        );
        let m_rect = Rect::from_min_max(p1, p2);
        painter.rect_filled(
            m_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(86, 156, 214, 40),
        );
        painter.rect_stroke(
            m_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, accent),
            StrokeKind::Inside,
        );
    }

    // 6. Handle Toolbox drag-and-drop ghost preview & drop onto canvas.
    if let Some(kind) = state.dragging_toolbox_kind {
        if let Some(pointer) = ui.ctx().pointer_interact_pos() {
            if form_surface_rect.contains(pointer) {
                let (dw, dh) = kind.default_size();
                let ghost = Rect::from_center_size(pointer, Vec2::new(dw * zoom, dh * zoom));
                painter.rect_filled(
                    ghost,
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(86, 156, 214, 48),
                );
                painter.rect_stroke(
                    ghost,
                    CornerRadius::same(3),
                    Stroke::new(1.5_f32, accent),
                    StrokeKind::Inside,
                );
                painter.text(
                    ghost.center(),
                    Align2::CENTER_CENTER,
                    format!("+ {}", kind.display_name()),
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }

            if ui.input(|i| i.pointer.any_released()) {
                if form_surface_rect.contains(pointer) {
                    let canvas_pt = to_canvas(pointer);
                    doc.add_widget_at(kind, canvas_pt.x, canvas_pt.y);
                }
                state.dragging_toolbox_kind = None;
            }
        } else if !ui.input(|i| i.pointer.any_down()) {
            state.dragging_toolbox_kind = None;
        }
        return false;
    }

    // 7. Hover cursor over resize handles.
    if let Some(hover_pos) = response.hover_pos() {
        if let Some(sel_rect) = primary_canvas_rect {
            let sel_screen = Rect::from_min_max(
                to_screen(sel_rect.x, sel_rect.y),
                to_screen(sel_rect.right(), sel_rect.bottom()),
            );
            let is_root = doc.selected_id.as_deref() == Some(doc.design.root.id.as_str());
            if let Some(handle) = hit_test_resize_handle(sel_screen, hover_pos, is_root) {
                ui.ctx().set_cursor_icon(resize_cursor_icon(handle));
            }
        }
    }

    // 8. Double-click on a widget -> auto-bind primary event & jump to code.
    if response.double_clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let canvas_pt = to_canvas(pointer);
            if let Some(hit_id) = doc.hit_test(canvas_pt.x, canvas_pt.y) {
                if hit_id != doc.design.root.id {
                    doc.select(Some(hit_id.clone()));
                    if let Some(kind) = doc.find_widget(&hit_id).map(|w| w.kind) {
                        if let Some((ev_key, suffix)) = primary_event_for_kind(kind) {
                            let already_bound = doc
                                .find_widget(&hit_id)
                                .is_some_and(|w| w.events.contains_key(ev_key));
                            if !already_bound {
                                doc.push_undo_snapshot();
                                if let Some(widget) = doc.find_widget_mut(&hit_id) {
                                    widget.events.insert(
                                        ev_key.to_string(),
                                        format!("{}_{suffix}", widget.id),
                                    );
                                }
                            }
                            double_click_generate = true;
                            state.drag_mode = DesignerDragMode::None;
                            state.active_guides.clear();
                        }
                    }
                }
            }
        }
    }

    let shift_held = ui.input(|i| i.modifiers.shift);

    // 9. Pointer press -> resize, select/toggle-select, group move, or marquee selection.
    if !double_click_generate && (response.drag_started() || response.clicked()) {
        if let Some(pointer) = response.interact_pointer_pos() {
            let mut started_resize = false;
            if let (Some(sel_id), Some(sel_rect)) = (doc.selected_id.clone(), primary_canvas_rect) {
                let sel_screen = Rect::from_min_max(
                    to_screen(sel_rect.x, sel_rect.y),
                    to_screen(sel_rect.right(), sel_rect.bottom()),
                );
                let is_root = sel_id == doc.design.root.id;
                if let Some(handle) = hit_test_resize_handle(sel_screen, pointer, is_root) {
                    if let Some(local_rect) = doc.find_widget(&sel_id).map(|w| CanvasRect {
                        x: w.x,
                        y: w.y,
                        width: w.width,
                        height: w.height,
                    }) {
                        doc.push_undo_snapshot();
                        state.drag_mode = DesignerDragMode::Resizing {
                            id: sel_id,
                            handle,
                            start_local_rect: local_rect,
                            drag_origin_canvas: to_canvas(pointer),
                        };
                        started_resize = true;
                    }
                }
            }

            if !started_resize {
                let canvas_pt = to_canvas(pointer);
                if title_bar_rect.contains(pointer) {
                    doc.select(Some(doc.design.root.id.clone()));
                } else if let Some(hit_id) = doc.hit_test(canvas_pt.x, canvas_pt.y) {
                    if hit_id == doc.design.root.id {
                        if response.drag_started() {
                            state.drag_mode = DesignerDragMode::Marquee {
                                start_canvas: canvas_pt,
                                current_canvas: canvas_pt,
                            };
                        } else {
                            doc.select(Some(doc.design.root.id.clone()));
                        }
                    } else {
                        if shift_held {
                            doc.toggle_select(hit_id.clone());
                        } else if !doc.is_selected(&hit_id) {
                            doc.select(Some(hit_id.clone()));
                        }

                        if response.drag_started() {
                            let mut start_positions = Vec::new();
                            // Put clicked widget first so it drives alignment snapping.
                            if let Some((lx, ly)) = doc.find_widget(&hit_id).map(|w| (w.x, w.y)) {
                                start_positions.push((hit_id.clone(), lx, ly));
                            }
                            for other_id in doc.selected_non_root_ids() {
                                if other_id != hit_id {
                                    if let Some((lx, ly)) =
                                        doc.find_widget(&other_id).map(|w| (w.x, w.y))
                                    {
                                        start_positions.push((other_id, lx, ly));
                                    }
                                }
                            }
                            if !start_positions.is_empty() {
                                doc.push_undo_snapshot();
                                state.drag_mode = DesignerDragMode::Moving {
                                    start_positions,
                                    drag_origin_canvas: canvas_pt,
                                };
                            }
                        }
                    }
                } else if response.drag_started() {
                    state.drag_mode = DesignerDragMode::Marquee {
                        start_canvas: canvas_pt,
                        current_canvas: canvas_pt,
                    };
                } else {
                    doc.select(Some(doc.design.root.id.clone()));
                }
            }
        }
    }

    // 10. Active drag update.
    if response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let current_canvas = to_canvas(pointer);
            match &mut state.drag_mode {
                DesignerDragMode::Moving {
                    start_positions,
                    drag_origin_canvas,
                } => {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    let dx = current_canvas.x - drag_origin_canvas.x;
                    let dy = current_canvas.y - drag_origin_canvas.y;
                    state.active_guides = doc.move_group_from(start_positions, dx, dy);
                    let moving_ids: Vec<String> = start_positions
                        .iter()
                        .map(|(id, _, _)| id.clone())
                        .collect();
                    let current_parent = moving_ids.first().and_then(|id| doc.find_parent_id(id));
                    state.drop_target_container = doc
                        .find_drop_container_for(&moving_ids, current_canvas.x, current_canvas.y)
                        .filter(|(cid, _)| current_parent.as_deref() != Some(cid.as_str()));
                }
                DesignerDragMode::Resizing {
                    id,
                    handle,
                    start_local_rect,
                    drag_origin_canvas,
                } => {
                    ui.ctx().set_cursor_icon(resize_cursor_icon(*handle));
                    let dx = current_canvas.x - drag_origin_canvas.x;
                    let dy = current_canvas.y - drag_origin_canvas.y;
                    doc.resize_widget_from(id, *start_local_rect, *handle, dx, dy);
                    state.active_guides.clear();
                }
                DesignerDragMode::Marquee {
                    current_canvas: cur,
                    ..
                } => {
                    *cur = current_canvas;
                }
                DesignerDragMode::None => {}
            }
        }
    }

    if response.drag_stopped() {
        match &state.drag_mode {
            DesignerDragMode::Moving {
                start_positions, ..
            } => {
                if let Some((target_id, _)) = state.drop_target_container.take() {
                    let moving_ids: Vec<String> = start_positions
                        .iter()
                        .map(|(id, _, _)| id.clone())
                        .collect();
                    let _ = doc.reparent_widgets(&moving_ids, &target_id);
                }
            }
            DesignerDragMode::Marquee {
                start_canvas,
                current_canvas,
            } => {
                let marquee = CanvasRect {
                    x: start_canvas.x.min(current_canvas.x),
                    y: start_canvas.y.min(current_canvas.y),
                    width: (current_canvas.x - start_canvas.x).abs(),
                    height: (current_canvas.y - start_canvas.y).abs(),
                };
                if marquee.width > 4.0 || marquee.height > 4.0 {
                    doc.select_in_rect(marquee);
                }
            }
            DesignerDragMode::Resizing { .. } | DesignerDragMode::None => {}
        }
        state.drag_mode = DesignerDragMode::None;
        state.active_guides.clear();
        state.drop_target_container = None;
    }

    double_click_generate
}

fn handle_screen_rect(rect: Rect, handle: ResizeHandle) -> Rect {
    let (u, v) = handle.normalized_pos();
    let center = Pos2::new(
        rect.min.x + rect.width() * u,
        rect.min.y + rect.height() * v,
    );
    Rect::from_center_size(center, Vec2::splat(HANDLE_SIZE))
}

fn hit_test_resize_handle(rect: Rect, pointer: Pos2, is_root: bool) -> Option<ResizeHandle> {
    for handle in ResizeHandle::ALL {
        if is_root
            && !matches!(
                handle,
                ResizeHandle::East | ResizeHandle::South | ResizeHandle::SouthEast
            )
        {
            continue;
        }
        if handle_screen_rect(rect, handle)
            .expand(3.0)
            .contains(pointer)
        {
            return Some(handle);
        }
    }
    None
}

fn resize_cursor_icon(handle: ResizeHandle) -> CursorIcon {
    match handle {
        ResizeHandle::NorthWest | ResizeHandle::SouthEast => CursorIcon::ResizeNwSe,
        ResizeHandle::NorthEast | ResizeHandle::SouthWest => CursorIcon::ResizeNeSw,
        ResizeHandle::North | ResizeHandle::South => CursorIcon::ResizeVertical,
        ResizeHandle::East | ResizeHandle::West => CursorIcon::ResizeHorizontal,
    }
}

fn primary_event_for_kind(kind: WidgetKind) -> Option<(&'static str, &'static str)> {
    match kind {
        WidgetKind::Button
        | WidgetKind::LinkButton
        | WidgetKind::Label
        | WidgetKind::Image
        | WidgetKind::Panel
        | WidgetKind::StackPanel
        | WidgetKind::Grid
        | WidgetKind::GroupBox
        | WidgetKind::ScrollViewer
        | WidgetKind::Card
        | WidgetKind::Icon
        | WidgetKind::Chart => Some(("on_click", "Click")),
        WidgetKind::TextBox | WidgetKind::TextArea | WidgetKind::PasswordBox => {
            Some(("on_text_changed", "TextChanged"))
        }
        WidgetKind::CheckBox
        | WidgetKind::RadioButton
        | WidgetKind::ToggleSwitch
        | WidgetKind::ToggleButton => Some(("on_checked_changed", "CheckedChanged")),
        WidgetKind::ComboBox
        | WidgetKind::ListBox
        | WidgetKind::DataGrid
        | WidgetKind::TabControl
        | WidgetKind::TreeView => Some(("on_selection_changed", "SelectionChanged")),
        WidgetKind::Slider | WidgetKind::NumericUpDown => {
            Some(("on_value_changed", "ValueChanged"))
        }
        WidgetKind::DatePicker => Some(("on_date_changed", "DateChanged")),
        WidgetKind::MenuBar | WidgetKind::ToolBar => Some(("on_click", "Click")),
        WidgetKind::Window
        | WidgetKind::ProgressBar
        | WidgetKind::Separator
        | WidgetKind::StatusBar => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_resize_handles_restricts_root_and_allows_all_for_children() {
        let rect = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 200.0));
        // Root form allows East, South, SouthEast, but rejects NorthWest / North / West
        assert_eq!(
            hit_test_resize_handle(rect, Pos2::new(300.0, 200.0), true),
            Some(ResizeHandle::SouthEast)
        );
        assert_eq!(
            hit_test_resize_handle(rect, Pos2::new(300.0, 150.0), true),
            Some(ResizeHandle::East)
        );
        assert_eq!(
            hit_test_resize_handle(rect, Pos2::new(100.0, 100.0), true),
            None
        );

        // Child widget exposes all 8 handles
        assert_eq!(
            hit_test_resize_handle(rect, Pos2::new(100.0, 100.0), false),
            Some(ResizeHandle::NorthWest)
        );
        assert_eq!(
            resize_cursor_icon(ResizeHandle::NorthWest),
            CursorIcon::ResizeNwSe
        );
        assert_eq!(
            resize_cursor_icon(ResizeHandle::East),
            CursorIcon::ResizeHorizontal
        );
    }

    #[test]
    fn primary_event_mapping_covers_v15_and_classic_widgets() {
        assert_eq!(
            primary_event_for_kind(WidgetKind::Button),
            Some(("on_click", "Click"))
        );
        assert_eq!(
            primary_event_for_kind(WidgetKind::DataGrid),
            Some(("on_selection_changed", "SelectionChanged"))
        );
        assert_eq!(
            primary_event_for_kind(WidgetKind::Chart),
            Some(("on_click", "Click"))
        );
        assert_eq!(
            primary_event_for_kind(WidgetKind::Card),
            Some(("on_click", "Click"))
        );
        assert_eq!(
            primary_event_for_kind(WidgetKind::TextBox),
            Some(("on_text_changed", "TextChanged"))
        );
        assert_eq!(primary_event_for_kind(WidgetKind::Separator), None);
        assert_eq!(primary_event_for_kind(WidgetKind::Window), None);
    }
}
